//! Quarry Drop: ledges, ramps and gaps on the way down into a stone quarry.
//!
//! The road's own surface is the haul road, which runs down the right side all the way: no jumps, but
//! gravel and dump trucks. Beside it the ledges stay level while it goes down, so they end high above it.
//! `floor` says how high. It is never below the haul road, which is why nobody can be trapped down there:
//! whoever comes short lands in rubble or water, and drives on from there.

use crate::{exact::Exact, *};

/// The haul road is to the right of this, and the ledges to the left.
pub const SIDE: f32 = 13.0;
/// The barrier on the far side of the haul road.
pub const EDGE: f32 = 25.0;
/// Trucks keep to these two lines, the first one your way.
pub const HAUL: [f32; 2] = [16.3, 22.0];
const HAUL_SPEED: f32 = 13.0;

/// What lies in a gap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Below {
    Rubble,
    /// Dump trucks side by side, right up to the ledge. One can land on them.
    Trucks,
    /// A belt that carries stones across, and slow balls along.
    Belt,
    Pond,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jump {
    /// Where the ledge begins to stand out above the haul road. A climb starts there too.
    pub from: f32,
    /// Its end, and where the far side begins.
    pub lip: f32,
    pub land: f32,
    /// How steep the ramp gets at the lip, and how long it is.
    pub kick: f32,
    pub ramp: f32,
    /// A steeper ramp on the left, for those who dare.
    pub dare: bool,
    pub below: Below,
}

const fn jump(from: f32, lip: f32, land: f32, kick: f32, ramp: f32, dare: bool, below: Below) -> Jump {
    Jump { from, lip, land, kick, ramp, dare, below }
}

pub const JUMPS: [Jump; 7] = [
    jump(10.0, 75.0, 110.0, 0.10, 24.0, false, Below::Rubble),
    jump(435.0, 540.0, 588.0, 0.12, 26.0, false, Below::Belt),
    jump(960.0, 1075.0, 1140.0, 0.14, 30.0, true, Below::Rubble),
    jump(1480.0, 1580.0, 1632.0, 0.14, 28.0, false, Below::Trucks),
    jump(1905.0, 2015.0, 2083.0, 0.16, 30.0, true, Below::Belt),
    jump(2385.0, 2450.0, 2472.0, 0.10, 20.0, false, Below::Rubble),
    jump(2725.0, 2815.0, 2878.0, 0.15, 30.0, false, Below::Pond),
];
/// Start, end and how much higher the end is (m), of the haul road. In the order of `JUMPS`.
pub(crate) const CLIMBS: [(f32, f32, f32); 7] = [
    (10.0, 215.0, -12.0),
    (435.0, 695.0, -20.0),
    (960.0, 1245.0, -26.0),
    (1480.0, 1715.0, -21.0),
    (1905.0, 2185.0, -29.0),
    (2385.0, 2540.0, -10.0),
    (2725.0, 2970.0, -26.0),
];
/// Six right-hand corners of 90 degrees, further in every time round.
pub(crate) const BENDS: [(f32, f32, f32); 6] = [
    (235.0, 405.7, 80.0),
    (737.7, 908.4, 80.0),
    (1298.4, 1469.1, 80.0),
    (1721.1, 1891.8, 80.0),
    (2201.8, 2372.5, 80.0),
    (2544.5, 2715.2, 80.0),
];

/// Height of the loads that one can land on, and how far they reach short of the far side.
pub const LOADS: f32 = 4.0;
pub const LOADS_END: f32 = 6.0;
/// The steep ramp is on the left of the first of these, and the usual one on the right of the second.
pub const DARE: (f32, f32) = (-5.0, -2.0);
/// How many times as steep it is.
const DARING: f32 = 1.9;

/// Wheels and balls get over an edge as high as this.
pub(crate) const STEP: f32 = 0.7;
/// Higher above the ground than this is in the air.
pub(crate) const OFF: f32 = 0.06;
/// Overlaps with a cliff are undone no faster than this many meters a step, so that nothing jumps.
pub(crate) const AWAY: f32 = 0.08;
/// How hard the driver can lean to one side in the air, m/s^2.
pub(crate) const LEAN: f32 = 3.5;
/// What springs with a lot of travel do: keep this share of a lip to themselves, lean this much more in the air, and
/// take this much out of a landing.
pub(crate) const SPRINGS: (f32, f32, f32) = (0.22, 0.6, 0.35);
/// All of the rider's weight at the back springs off a lip with this much more of it, and at the front soaks up as much.
const PRELOADS: f32 = 0.20;
/// Wheels with that much travel stay on ground that falls away from them no faster than this, m/s.
const FOLLOWS: f32 = 1.2;
/// And they swallow this share of how fast a row of small bumps would throw them up, so that it skims over their tops.
const SWALLOWS: f32 = 0.72;
/// Slow balls roll on at this speed where no car could get behind them.
const FLOW: f32 = 10.0;
/// And for this far past a gap, or there would be a rock face right behind whoever wants to hit them.
const RUN_UP: f32 = 35.0;

/// Seconds in the air from which it pays.
const SHOWY: f32 = 0.6;
/// Landing harder than the first of these (m/s) is not clean and pays less, and from the second on it breaks things
/// instead. Whoever took the steep ramp is a little harder.
const CLEAN: f32 = 21.5;
pub(crate) const HARD: f32 = 24.5;
/// Sideways by more than this neither (radians).
const STRAIGHT: f32 = 0.35;

/// A place where the rock is blown up every now and then, across and along the road.
pub const BLASTS: [(f32, f32); 5] = [(-7.0, 470.0), (-6.5, 930.0), (-7.0, 1712.0), (-7.0, 2185.0), (-7.0, 2362.0)];
/// Steps from one blast to the next, and how long before it there is a warning.
pub const BLAST_EVERY: u32 = 15 * TICK_RATE;
pub const BLAST_WARNING: u32 = 4 * TICK_RATE;
/// It throws up whatever is closer than this (m).
pub const BLAST_REACH: f32 = 7.0;

/// Steps since the last blast at one of the `BLASTS`. They take turns, so that a good run meets some of them.
pub fn since_blast(place: usize, tick: u32) -> u32 {
    (tick + place as u32 * 5 * TICK_RATE / 2) % BLAST_EVERY
}

/// How hard a blast at this very step throws up what is at `(x, s)`: 0..1.
fn blown(x: f32, s: f32, tick: u32) -> f32 {
    let near = |i: usize| 1.0 - (x - BLASTS[i].0).long_side(s - BLASTS[i].1) / BLAST_REACH;
    let now = (0..BLASTS.len()).filter(|&i| since_blast(i, tick) == 0);
    now.map(near).fold(0.0, f32::max)
}

impl Jump {
    /// How high the ramp is at a place, how steep across and along.
    fn ramp(&self, x: f32, s: f32) -> (f32, f32, f32) {
        let into = s - self.lip + self.ramp;
        if into <= 0.0 {
            return (0.0, 0.0, 0.0);
        }
        let (mut times, mut turn) = (1.0, 0.0);
        if self.dare {
            let wide = DARE.1 - DARE.0;
            let t = ((DARE.1 - x) / wide).clamp(0.0, 1.0);
            times += (DARING - 1.0) * t * t * (3.0 - 2.0 * t);
            turn = -(DARING - 1.0) * 6.0 * t * (1.0 - t) / wide;
        }
        let up = self.kick * into * into / (2.0 * self.ramp);
        (up * times, up * turn, self.kick * into / self.ramp * times)
    }

    /// Where the solid part ends: the ledge, or the loads of the trucks in front of it.
    fn end(&self) -> f32 {
        if self.below == Below::Trucks { self.land - LOADS_END } else { self.lip }
    }
}

/// The jump whose ledge or gap is at this distance.
pub fn jump_at(s: f32) -> Option<&'static Jump> {
    JUMPS.iter().find(|j| s > j.from && s < j.land)
}

/// How high the ground is above the haul road.
pub fn floor(x: f32, s: f32) -> f32 {
    let Some(j) = jump_at(s).filter(|_| x < SIDE) else { return 0.0 };
    if s <= j.lip {
        let road = Road::QuarryDrop;
        road.elevation(j.from) - road.elevation(s) + j.ramp(x, s).0
    } else if s < j.end() {
        LOADS
    } else {
        0.0
    }
}

/// How steep that is, across and along.
pub fn slope(x: f32, s: f32) -> (f32, f32) {
    match jump_at(s).filter(|j| x < SIDE && s <= j.lip) {
        Some(j) => {
            let (_, across, along) = j.ramp(x, s);
            (across, along - Road::QuarryDrop.climb(s))
        }
        None => (0.0, 0.0),
    }
}

/// Down between a ledge and the far side.
pub fn in_gap(x: f32, s: f32) -> bool {
    x < SIDE && jump_at(s).is_some_and(|j| s > j.lip)
}

/// Water, which slows a car down and which a fast ball skips over.
pub fn is_wet(x: f32, s: f32) -> bool {
    x < SIDE && jump_at(s).is_some_and(|j| s > j.lip && j.below == Below::Pond)
}

pub(crate) fn ground(x: f32, s: f32) -> Ground {
    if in_gap(x, s) {
        Ground::Sand
    } else if x > SIDE || x < -ROUGH {
        Ground::Gravel
    } else {
        Ground::Road
    }
}

/// The face of a ledge that something at this height touches, whose middle is not on top of it: which way is
/// out of the rock, and how deep it is in there. `reach` is how far it reaches across and along.
pub(crate) fn cliff(x: f32, y: f32, s: f32, reach: (f32, f32)) -> Option<((f32, f32), f32)> {
    if x >= SIDE {
        let over = SIDE + reach.0 - x;
        return (over > 0.0 && floor(SIDE - 0.1, s) > y + STEP).then_some(((1.0, 0.0), over));
    }
    let j = jump_at(s)?;
    // The front of the loads is lower than the ledge behind them.
    [j.end(), j.lip].into_iter().find_map(|end| {
        let over = end + reach.1 - s;
        (s >= end && over > 0.0 && floor(x, end - 0.01) > y + STEP).then_some(((0.0, 1.0), over))
    })
}

/// Which way is off a ledge for something that has sunk below the top of it with its middle just over the edge.
pub(crate) fn edge(x: f32, y: f32, s: f32, reach: f32) -> Option<(f32, f32)> {
    let j = jump_at(s).filter(|_| x < SIDE && floor(x, s) > y + STEP)?;
    let ahead = [j.lip, j.end()].into_iter().map(|end| end - s).find(|d| (0.0..reach).contains(d));
    let beside = SIDE - x;
    match ahead {
        Some(d) if d <= beside => Some((0.0, 1.0)),
        _ => (beside < reach).then_some((1.0, 0.0)),
    }
}

/// How far a car gets that leaves the ground at this height above the far side, rising and going this fast.
pub(crate) fn flight(y: f32, rise: f32, speed: f32, gravity: f32) -> f32 {
    speed * (rise + (rise * rise + 2.0 * gravity * y.max(0.0)).sqrt()) / gravity
}

/// How many times as fast as the lip itself springs with a lot of travel go up from it, with the rider's weight this far ahead.
pub(crate) fn hop(springy: f32, ahead: f32) -> f32 {
    1.0 - (SPRINGS.0 + PRELOADS * ahead) * springy
}

/// How far a car flies that goes over a lip between these two places at this speed. For the bot's plans.
pub(crate) fn leaps(road: Road, x: f32, from: f32, to: f32, speed: f32) -> Option<f32> {
    let lip = road.over_lip(x, from, to)?;
    // The haul road falls away anyway, so that only counts for bikes.
    let steep = if road == Road::QuarryDrop { over_lip(x, from, to)?.ramp(x, lip).2 } else { road.slope(x, lip).1 };
    Some(flight(road.floor(x, lip), steep * speed, speed, road.gravity(lip)))
}

/// The same for a bike, which counts on the road below falling away from it.
pub(crate) fn rides_off(road: Road, x: f32, from: f32, to: f32, speed: f32, springy: f32) -> Option<f32> {
    let lip = road.over_lip(x, from, to)?;
    Some(flight(road.floor(x, lip), road.slope(x, lip).1 * speed * hop(springy, 0.0), speed, road.gravity(lip)))
}

/// The jump that whatever went from one of these places to the other has just left.
pub fn over_lip(x: f32, from: f32, to: f32) -> Option<&'static Jump> {
    JUMPS.iter().find(|j| from <= j.lip && to > j.lip).filter(|_| x < SIDE)
}

/// How fast a bike may be here to stay on it after the next jump, if it brakes from now on.
pub(crate) fn dares(x: f32, s: f32, cycle: &bike::Cycle) -> f32 {
    let near = |j: &&Jump| s <= j.lip && s > j.lip - 200.0;
    let Some(j) = JUMPS.iter().find(near).filter(|_| x < SIDE) else { return f32::MAX };
    // Whoever flies too far comes down where the slope has ended, and that is what hurts.
    let lands = |speed: f32| {
        let dt = 1.0 / 60.0;
        let mut s = j.lip;
        let mut fall = Fall { y: floor(x, s), rise: slope(x, s).1 * speed * hop(cycle.springy, 0.0) };
        while fall.y > 0.0 {
            fall.rise -= (GRAVITY + Road::QuarryDrop.crest(s) * speed * speed) * dt;
            (fall.y, s) = (fall.y + fall.rise * dt, s + speed * dt);
        }
        -fall.rise * (1.0 - SPRINGS.2 * cycle.springy)
    };
    let fastest = (0..12).map(|i| 68.0 - 2.5 * i as f32).find(|v| lands(*v) < cycle.lands() - 0.8);
    fastest.map_or(40.0, |v| (v * v + 2.0 * 7.0 * (j.lip - s)).sqrt())
}

/// How far across where it goes a bike lies in the air with all of the weight to one side, in radians.
const WHIPS: f32 = 0.70;

impl Car {
    /// `Car::roll` on ground that goes up and down, and off its edges. `fall` is how high the car is.
    pub(crate) fn leap(&mut self, input: Input, boosting: bool, road: Road, harm: Harm, weather: Weather, dt: f32) -> Option<Blow> {
        if self.fall.y >= 0.0 && self.bike.is_none() && !self.kind.is_bike() {
            let blow = self.tumble(input, boosting, road, harm, weather, dt);
            if let Some(hit) = blow {
                self.jolt((-hit.from.0 * hit.lost, -hit.from.1 * hit.lost), tumble::BARRIER);
            }
            return blow;
        }
        let (was, before) = (self.body(), self.fall);
        let (balance, springy) = (self.bike, self.kind.spec().springy());
        let flies = balance.is_some_and(|b| b.flying) || before.y > road.floor(was.x, was.s) + OFF;
        let mut blow = self.roll(input, boosting, road, harm, weather, dt);
        if before.y < 0.0 {
            // In the hole, which has its own rules.
            return blow;
        }
        let bend = road.curvature(was.s);
        let mut b = self.body();
        if flies && blow.is_none() {
            // Tires do nothing up here, and a bend turns away underneath. The driver can lean a little, and the
            // car turns its nose to where it is going by itself, so that a landing can be saved.
            let along = was.vs / (1.0 - bend * was.x);
            let leans = LEAN * (1.0 + SPRINGS.1 * springy);
            b.vx = was.vx + (input.steer.clamp(-1.0, 1.0) * leans - bend * was.vs * along) * dt;
            b.vs = was.vs + bend * was.vx * along * dt;
            let off = wrap(was.yaw - b.vx.angle_over(b.vs));
            let (off, home, slows) = match balance {
                Some(now) => {
                    // A rider who throws the back out to one side has the nose point to the other, and gets it straight again
                    // by letting go of it. On `Relaxed` they do so in time.
                    let late = input.help == Help::Relaxed && self.aloft(road, &was) < 0.4;
                    let to = if late { 0.0 } else { now.weight.0 * WHIPS * (0.6 + 0.4 * springy) };
                    (off + to, 24.0, 8.0)
                }
                None => (off, 7.0, 3.0),
            };
            let home = if was.vs > 8.0 { off.sine() * home } else { 0.0 };
            b.spin = was.spin - (was.spin * slows + home) * dt;
            b.yaw = wrap(was.yaw + (b.spin - bend * along) * dt);
            b.x = was.x + b.vx * dt;
            b.s = road.hold(was.s + b.vs / (1.0 - bend * b.x) * dt);
            if self.kind.is_bike() {
                self.soar(balance.unwrap_or_default(), &input, road, &b, dt);
            }
        } else if self.speed.abs() > 0.3 || input.throttle.max(input.brake) > 0.02 && !input.handbrake {
            // `roll` only knows how steep the haul road is.
            let (across, along) = road.slope(b.x, b.s);
            if !road.is_dirt() {
                // There it is a bank that turns the bike with it: see `Car::ride`.
                b.vx -= 9.81 * across * dt;
            }
            b.vs -= 9.81 * along * dt;
        }
        b.y = before.y;
        let face = if road == Road::QuarryDrop { cliff(b.x, b.y, b.s, (b.reach((1.0, 0.0)), b.reach((0.0, 1.0)))) } else { None };
        if let Some((n, over)) = face {
            let (lost, at) = b.off_plane((-n.0, -n.1), (n.1, n.0), over.min(AWAY));
            if blow.is_none_or(|b| b.lost < lost) {
                blow = Some(Blow::on(&b, lost, at, (-n.0, -n.1)));
            }
        }
        if road.floor(b.x, b.s) > b.y + 2.0 * STEP {
            // Into the rock faster than it was pushed out of it.
            (b.x, b.s) = (was.x, was.s);
        }
        let along = b.vs / (1.0 - bend * b.x);
        // A bike on one wheel turns about its middle from here on, which is higher up than on two.
        let mut fall = Fall { y: before.y + self.lifted_off(balance), ..before };
        let over_lip = !flies && fall.rise > 0.0 && road.over_lip(b.x, was.s, b.s).is_some();
        if over_lip {
            fall.rise *= hop(springy, balance.map_or(0.0, |b| b.weight.1));
        }
        fall.rise -= (road.gravity(b.s) + road.crest(b.s) * along * along) * dt;
        fall.y += fall.rise * dt;
        let ground = road.floor(b.x, b.s);
        let (dx, ds) = road.slope(b.x, b.s);
        let climb = dx * b.vx + ds * along;
        let drop = fall.rise - climb;
        let steep = (dx * b.yaw.sine() + ds * b.yaw.cosine()).arctangent();
        // What only leaves a lip behind can't touch down on the far side of it.
        let hangs = if drop < 0.0 { self.hangs(steep) } else { 0.0 };
        let throws = if road.has_whoops(b.s) { climb * (1.0 - SWALLOWS * springy) } else { climb };
        if over_lip && drop > 1.0 + FOLLOWS * springy {
            // Most of this step may still have been on the way up, which the wheels have all of.
            fall.y = fall.y.max(ground);
        } else if fall.y + hangs <= ground {
            self.touch_down(steep, input.help);
            fall = Fall { y: ground, rise: if drop < -6.0 { throws - drop * 0.12 * (1.0 - springy) } else { throws } };
        } else if !flies && fall.y < ground + OFF && drop < 1.0 + FOLLOWS * springy && !self.lifts_off(road) {
            fall = Fall { y: ground, rise: throws };
            self.touch_down(steep, input.help);
        }
        self.fall = fall;
        (self.x, self.s, self.spin) = (b.x, b.s, b.spin.clamp(-7.0, 7.0));
        let (sin, cos) = b.yaw.sine_cosine();
        self.set_motion(b.yaw, b.vx * sin + b.vs * cos, b.vx * cos - b.vs * sin);
        blow
    }
}

// --------------------------------------------------------------------- Ball

/// Whether a ball lies on the ground.
pub fn is_down(ball: &Ball) -> bool {
    ball.pos.y <= floor(ball.pos.x, ball.pos.s) + BALL_RADIUS + 0.03
}

/// One step of a ball: as on any road, but up and down, off the ledges and against their faces.
pub(crate) fn roll(ball: &mut Ball, dt: f32) -> BallEvent {
    let road = Road::QuarryDrop;
    let mut event = BallEvent::None;
    if ball.teed {
        return event;
    }
    let gravity = ball.gravity(Road::QuarryDrop);
    let (pos, vel) = (&mut ball.pos, &mut ball.vel);
    let bend = road.curvature(pos.s);
    let along = vel.s / (1.0 - bend * pos.x);
    let (dx, ds) = slope(pos.x, pos.s);
    let grounded = pos.y <= floor(pos.x, pos.s) + BALL_RADIUS + 0.03 && (vel.y - dx * vel.x - ds * along).abs() < 0.5;
    if grounded {
        let (gap, wet) = (in_gap(pos.x, pos.s), is_wet(pos.x, pos.s));
        let slowdown = if gap && !wet { SAND_SLOWDOWN } else { ROLL_SLOWDOWN } * dt;
        vel.s -= vel.s.clamp(-slowdown, slowdown);
        vel.s -= GRAVITY * (road.climb(pos.s) + ds) * dt;
        vel.x -= GRAVITY * dx * dt;
        vel.x *= (-0.9 * dt).exponential();
        // Up on the loads, down on the belt or in the pond, nobody could play it.
        let carried = pos.x < SIDE && JUMPS.iter().any(|j| pos.s > j.lip && pos.s < j.land + RUN_UP);
        if carried && vel.s < FLOW {
            vel.s = (vel.s + 2.0 * SAND_SLOWDOWN * dt).min(FLOW);
        }
        let to_hole = COURSE_LENGTH - pos.s;
        if to_hole < FUNNEL_LENGTH {
            vel.x += (-pos.x * 3.0 - vel.x * 2.0) * dt;
            if to_hole < -HOLE_HALF_SIZE {
                vel.s -= 10.0 * dt;
            }
        } else if vel.s.abs() < 10.0 {
            // As everywhere, slow balls settle at the side, out of the way of the trucks.
            vel.x += (((GUTTER - pos.x) * 3.0).clamp(-4.0, 4.0) - vel.x * 0.8) * dt;
        }
    } else {
        let slowdown = AIR_SLOWDOWN * dt;
        vel.s -= vel.s.clamp(-slowdown, slowdown);
        vel.y -= (gravity + road.crest(pos.s) * along * along) * dt;
    }
    vel.x += ball.curl * dt;
    ball.curl *= 1.0 - 0.9 * dt;
    let (x, s) = (vel.x, vel.s);
    vel.x -= bend * s * along * dt;
    vel.s += bend * x * along * dt;
    let was = *pos;
    pos.x += vel.x * dt;
    pos.y += vel.y * dt;
    pos.s += along * dt;

    if let Some((n, over)) = cliff(pos.x, pos.y - BALL_RADIUS, pos.s, (BALL_RADIUS, BALL_RADIUS)) {
        (pos.x, pos.s) = (pos.x + n.0 * over, pos.s + n.1 * over);
        let meeting = -(vel.x * n.0 + vel.s * n.1);
        if meeting > 0.0 {
            (vel.x, vel.s) = (vel.x + n.0 * meeting * 1.5, vel.s + n.1 * meeting * 1.5);
            if meeting > 2.0 {
                event = BallEvent::Barrier;
            }
        }
    }
    if floor(pos.x, pos.s) > pos.y - BALL_RADIUS + 2.0 * STEP {
        // Into a face at high speed.
        let side = was.x >= SIDE;
        (pos.x, pos.s) = (was.x, was.s);
        if side { vel.x = vel.x.abs() * 0.5 } else { vel.s = vel.s.abs() * 0.5 }
        event = BallEvent::Barrier;
    }

    let low = floor(pos.x, pos.s) + BALL_RADIUS;
    let (dx, ds) = slope(pos.x, pos.s);
    let climb = dx * vel.x + ds * vel.s;
    let drop = vel.y - climb;
    if pos.y <= low {
        pos.y = low;
        let skips = is_wet(pos.x, pos.s) && vel.s > 18.0;
        if skips && drop < -1.0 {
            vel.s *= 0.9;
        }
        let spring = if skips { 0.55 } else if in_gap(pos.x, pos.s) { 0.2 } else { 0.45 };
        vel.y = if drop < -3.0 { climb - drop * spring } else { climb };
    } else if grounded && pos.y < low + 0.03 && drop < 1.0 {
        (pos.y, vel.y) = (low, climb);
    }

    let (left, right) = (BALL_RADIUS - HALF_ROAD, EDGE - BALL_RADIUS);
    if pos.x < left || pos.x > right {
        pos.x = pos.x.clamp(left, right);
        ball.curl = 0.0;
        if vel.x * pos.x > 0.0 {
            if vel.x.abs() > 2.0 {
                event = BallEvent::Barrier;
            }
            vel.x *= -0.6;
        }
    }
    if pos.s < BALL_START {
        pos.s = BALL_START;
        vel.s = (vel.s.abs() * 0.5).max(14.0);
    }
    if pos.s > BACKSTOP - BALL_RADIUS {
        pos.s = BACKSTOP - BALL_RADIUS;
        vel.s = -vel.s.abs() * 0.3;
    }
    if over_hole(pos.x, pos.s) && pos.y < BALL_RADIUS + 0.6 {
        event = if vel.s.abs() < HOLE_MAX_SPEED { BallEvent::Holed } else { BallEvent::Skipped };
    }
    event
}

/// What a car does to a ball up there: `touch` takes the car to be on the ground.
pub(crate) fn hit(car: &Car, ball: &Ball, lob: bool) -> Option<(Ball, f32)> {
    if car.fall.caught() {
        return None;
    }
    let Fall { y, rise } = car.fall;
    let low = Ball { pos: Vec3 { y: ball.pos.y - y, ..ball.pos }, vel: Vec3 { y: ball.vel.y - rise, ..ball.vel }, ..*ball };
    let (mut after, meeting) = touch(car, &low, lob)?;
    after.pos.y += y;
    after.vel.y += rise;
    Some((after, meeting))
}

// -------------------------------------------------------------------- World

/// How the player's car is doing in the air.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flight {
    /// Steps since it left the ground, or 0.
    pub ticks: u32,
    /// How many flights ended well.
    pub clean: u32,
    /// How hard the wheels hit the ground that have come down already, m/s.
    met: f32,
}

impl World {
    /// Takes ordinary traffic off the course, and sends a few dump trucks along the haul road instead.
    pub(crate) fn open_quarry(&mut self) {
        let all = self.traffic.vehicles.len();
        let (usual, own) = self.traffic.vehicles.split_at(all - PLAYERS);
        // As random as the seed, and the same for everyone.
        let mut rng = Rng(usual.iter().fold(7, |h: u64, v| h.rotate_left(5) ^ v.start as u64));
        let count = usual.len() / LANES / 6;
        let mut vehicles = Vec::with_capacity(2 * count + PLAYERS);
        for (x, speed) in HAUL.into_iter().zip([HAUL_SPEED, -HAUL_SPEED]) {
            let slot = LOOP_LENGTH / count.max(1) as f32;
            vehicles.extend((0..count).map(|i| Vehicle {
                kind: Kind::Dumper,
                x,
                speed,
                color: (rng.next() * 1000.0) as u32,
                start: ((i as f32 * slot + rng.next() * (slot - 40.0)) as f64 * UNITS as f64) as i64,
            }));
        }
        vehicles.extend_from_slice(own);
        let left = vehicles.len();
        self.traffic.vehicles = vehicles.into();
        self.loose.clear();
        self.ride = self.own(self.me.into());
        self.slots = vec![0; left];
        self.taken = vec![false; left];
        self.woken = vec![0; left];
        self.stuck = vec![0; left];
        self.ahead = vec![false; left];
        self.in_way = vec![(f32::MAX, f32::MIN); left];
        self.quarry = Some(Flight::default());
        self.refresh_ahead();
    }

    /// The car after a step that began with it at `before`: blasts, points for its time in the air, and how it
    /// comes down.
    pub(crate) fn mind_flight(&mut self, before: Fall, events: &mut Vec<Event>) {
        let Some(mut flight) = self.quarry else { return };
        let b = self.car.body();
        let (road, quarry) = (self.road, self.road == Road::QuarryDrop);
        let ground = road.floor(b.x, b.s);
        let blown = if quarry { blown(b.x, b.s, self.tick) } else { 0.0 };
        if blown > 0.0 && b.y < ground + 1.5 && b.y >= 0.0 {
            self.car.thrown_up(self.car.fall.y.max(ground + 2.0 * OFF), self.car.fall.rise.max(0.0) + 6.0 + 6.0 * blown);
            events.push(Event::Bump(6.0));
        }
        let (dx, ds) = road.slope(b.x, b.s);
        let mut met = dx * b.vx + ds * b.vs - before.rise;
        let mut flies;
        if self.car.kind.is_bike() {
            flies = self.car.balance().flying;
        } else {
            // Four wheels don't all come down at once. The first of them says how hard it was.
            let touches = self.car.tumble.is_none_or(|t| t.load > 0.0 || t.scrapes);
            flight.met = if touches && flight.ticks > 0 { flight.met.max(met) } else { 0.0 };
            met = flight.met;
            flies = self.car.tumble.is_some_and(|t| t.load < 0.4 || t.tilt.up() < 0.8);
            if self.car.tumble.is_some_and(|t| t.scrapes) {
                // Nobody pays for coming down on the bodywork.
                (flight.ticks, flies) = (0, false);
            }
        }
        if flies {
            flight.ticks += 1;
        } else if flight.ticks > 0 {
            let seconds = std::mem::take(&mut flight.ticks) as f32 / TICK_RATE as f32;
            // Rubble gives way.
            let gap = quarry && in_gap(b.x, b.s);
            let met = if gap { met * 0.75 } else { met };
            let met = met * (1.0 - SPRINGS.2 * self.car.kind.spec().springy());
            if self.road.is_dirt() {
                let (heading, (forward, side)) = (self.car.heading(), self.car.split());
                let left = crate::dirt::sinks_in(forward, met, self.car.kind.spec().springy());
                self.car.set_motion(heading, left, side);
            }
            let lands = self.car.kind.spec().cycle.map_or(f32::MAX, |c| c.lands());
            if met > lands && self.crashed <= 0.0 {
                // The bike stops at the ground, and whoever sits on it does not.
                self.wear(Blow { lost: met - HARD, at: (0.0, 1.0), from: (0.0, 1.0) }, events);
                self.quarry = Some(flight);
                self.throw_off(Blow { lost: 4.0, at: (0.0, 1.0), from: (0.0, 1.0) }, events);
                return;
            }
            if met > HARD && self.crashed <= 0.0 {
                // On its nose, for all that the damage knows.
                let lost = met - HARD;
                self.wear(Blow { lost, at: (0.0, 1.0), from: (0.0, 1.0) }, events);
                events.push(Event::Bump(lost + 2.0));
            }
            let straight = self.car.drift.abs() < STRAIGHT && self.touched <= 0.0 && !gap;
            let clean = met < CLEAN;
            if straight && met <= HARD && seconds > SHOWY && self.car.speed > 8.0 && self.crashed <= 0.0 && self.phase == Phase::Playing {
                flight.clean += clean as u32;
                self.combo += 1;
                self.combo_left = COMBO_SECONDS;
                // It is easy to stay up where nothing weighs much.
                let points = if clean { 130.0 } else { 80.0 } * seconds * seconds * self.streak() * (road.gravity(b.s) / GRAVITY);
                self.boost = (self.boost + 0.12 * seconds).min(1.0);
                events.push(Event::Flew(seconds, points, clean));
                self.earn(points, events);
            }
        }
        self.quarry = Some(flight);
    }

    /// Blasts throw balls too, down the course.
    pub(crate) fn blow_up(&self, ball: &mut Ball, tick: u32) {
        let blown = blown(ball.pos.x, ball.pos.s, tick);
        if blown > 0.0 && is_down(ball) && !ball.teed {
            ball.vel.y = 8.0 + 6.0 * blown;
            ball.vel.s = ball.vel.s.max(0.0) + 12.0;
            ball.pos.y += 0.05;
        }
    }

    /// Whoever drops onto a dump truck bounces off its load.
    pub(crate) fn off_loads(&mut self, events: &mut Vec<Event>) {
        let high = Kind::Dumper.size().1;
        let me = self.car.body();
        if me.y < high - 1.2 || me.y > high || self.car.fall.rise > 0.0 {
            return;
        }
        let on = |&i: &u32| {
            self.traffic.vehicles[i as usize].kind == Kind::Dumper
                && self.vehicle(i as usize).is_some_and(|b| (b.x - me.x).abs() < b.half_width + 0.5 && (b.s - me.s).abs() < b.half_length + 0.5)
        };
        if self.near.iter().any(on) {
            self.car.thrown_up(high, (self.car.fall.rise * -0.5).clamp(4.0, 8.0));
            events.push(Event::Bump(4.0));
        }
    }
}
