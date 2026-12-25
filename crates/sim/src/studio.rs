//! Movie Studio: a road across the backlot, from one film set into the next.
//!
//! The two lanes in the middle belong to the films, so traffic only has the outer two on each side. What
//! stands or moves in the middle depends on nothing but the tick, and so it is the same for everybody.

use crate::{bodies::Contact, exact::Exact, foot::GIRTH, *};
use std::f32::consts::FRAC_PI_2;

/// Half as wide as the middle of the road that is kept clear of traffic.
pub const FILM_LANE: f32 = 3.7;

pub(crate) const BENDS: [(f32, f32, f32); 7] = [
    (440.0, 600.0, 120.0),
    (985.0, 1110.0, -120.0),
    (1420.0, 1560.0, 120.0),
    (1660.0, 1775.0, 110.0),
    (1775.0, 1960.0, -110.0),
    (1960.0, 2075.0, 110.0),
    (2370.0, 2490.0, -120.0),
];

/// Where one film ends and the next begins: each of these is a dark hangar that the road runs through.
pub const HANGARS: [(f32, f32); 6] =
    [(95.0, 150.0), (610.0, 665.0), (1115.0, 1170.0), (1570.0, 1625.0), (2090.0, 2145.0), (2500.0, 2555.0)];

/// The film whose set this is: 0 for the avenue before the first, then 1 to 6. It changes half way through a hangar.
pub fn film(s: f32) -> usize {
    HANGARS.iter().filter(|h| s > (h.0 + h.1) / 2.0).count()
}

/// Things weigh less than half on the moon.
const MOON: f32 = 5.5;

pub fn gravity(s: f32) -> f32 {
    if film(s) == 2 { MOON } else { GRAVITY }
}

// -------------------------------------------------------------------- Ramps

/// A ramp in the middle of the road. One can drive off its sides, and up its back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ramp {
    pub lip: f32,
    /// How long it is, how steep at the lip, and how long the back is.
    pub long: f32,
    pub kick: f32,
    pub back: f32,
}

/// The rim of a crater on the moon, and the stunt ramp by the ship.
pub const RAMPS: [Ramp; 2] =
    [Ramp { lip: 800.0, long: 26.0, kick: 0.10, back: 14.0 }, Ramp { lip: 2225.0, long: 28.0, kick: 0.15, back: 9.0 }];
/// They are at full height this far from the middle of the road, and end here.
pub const SIDES: (f32, f32) = (2.4, 4.3);
/// Knee-deep water behind the second ramp. Whoever takes that fast enough doesn't get wet.
pub const POOL: (f32, f32) = (2238.0, 2280.0);

impl Ramp {
    pub fn high(&self) -> f32 {
        self.kick * self.long / 2.0
    }

    fn has(&self, s: f32) -> bool {
        s > self.lip - self.long && s < self.lip + self.back
    }

    /// Height, and how steep it is across and along.
    fn at(&self, x: f32, s: f32) -> (f32, f32, f32) {
        let wide = SIDES.1 - SIDES.0;
        let t = ((SIDES.1 - x.abs()) / wide).clamp(0.0, 1.0);
        let (share, turn) = (t * t * (3.0 - 2.0 * t), -6.0 * t * (1.0 - t) / wide * x.sign());
        let into = s - self.lip + self.long;
        let (up, along) = if s <= self.lip {
            (self.kick * into * into / (2.0 * self.long), self.kick * into / self.long)
        } else {
            (self.high() * (1.0 - (s - self.lip) / self.back), -self.high() / self.back)
        };
        (up * share, up * turn, along * share)
    }
}

pub fn floor(road: Road, x: f32, s: f32) -> f32 {
    road.ramps().iter().find(|r| r.has(s)).map_or(0.0, |r| r.at(x, s).0)
}

pub fn slope(road: Road, x: f32, s: f32) -> (f32, f32) {
    road.ramps().iter().find(|r| r.has(s)).map_or((0.0, 0.0), |r| {
        let (_, across, along) = r.at(x, s);
        (across, along)
    })
}

/// The end of the ramp that whatever went from one of these places to the other has just left.
pub(crate) fn over_lip(road: Road, x: f32, from: f32, to: f32) -> Option<f32> {
    road.ramps().iter().find(|r| from <= r.lip && to > r.lip && x.abs() < SIDES.1).map(|r| r.lip)
}

pub fn is_wet(x: f32, s: f32) -> bool {
    x.abs() < FILM_LANE && s > POOL.0 && s < POOL.1
}

pub(crate) fn ground(x: f32, s: f32) -> Ground {
    if is_wet(x, s) || x.abs() > ROUGH {
        Ground::Gravel
    } else if film(s) == 4 {
        Ground::Snow
    } else {
        Ground::Road
    }
}

// ------------------------------------------------------------------- Fronts

/// Three fronts of saloons that fall over one after the other, towards whoever comes along.
pub const FRONTS: [f32; 3] = [250.0, 325.0, 400.0];
/// How high they are, and half as wide. The barn door in the middle is this high, and half as wide.
pub const FRONT: (f32, f32) = (9.5, 3.9);
pub const DOOR: (f32, f32) = (5.0, 1.9);
/// How high it is off the road once it lies there, with the timber on its back.
pub const FLAT: f32 = 0.6;
/// Steps for which one stands, falls, lies flat and is pulled up again.
const STANDS: u32 = 3 * TICK_RATE;
const FALLS: u32 = TICK_RATE;
const LIES: u32 = 7 * TICK_RATE / 2;
const RISES: u32 = 2 * TICK_RATE;
/// The next one falls this much later: about as long as it takes to drive there.
const DOMINO: u32 = 17 * TICK_RATE / 10;
/// From this angle on it lies.
const DOWN_FLAT: f32 = 1.45;
/// Whatever is stuck in one is let out this fast, in meters a step.
const LET_OUT: f32 = 0.1;
/// Things closer together than this have no way out between them.
const SEAM: f32 = 0.16;
/// Plywood takes this share of the speed of a car, and of a ball.
const WOOD: (f32, f32) = (0.22, 0.35);

/// How far one of the `FRONTS` has fallen: from 0, standing, to a quarter turn, lying in the road.
pub fn fallen(front: usize, tick: u32) -> f32 {
    let every = STANDS + FALLS + LIES + RISES;
    let t = (tick + every - front as u32 * DOMINO % every) % every;
    let share = |t: u32, of: u32| t as f32 / of as f32;
    if t < STANDS {
        // It sways before it goes.
        let last = (share(t, STANDS) * 4.0 - 3.0).max(0.0);
        0.03 * last * (last * 14.0).sine().abs()
    } else if t < STANDS + FALLS {
        FRAC_PI_2 * share(t - STANDS, FALLS).squared()
    } else if t < STANDS + FALLS + LIES {
        FRAC_PI_2
    } else {
        let left = 1.0 - share(t - STANDS - FALLS - LIES, RISES);
        FRAC_PI_2 * left * left * (3.0 - 2.0 * left)
    }
}

/// A front that lies in the road, as three solid pieces around the hole of the door: across, along, half as wide and
/// half as long. Nothing while it stands or moves, see `meets` for that.
fn lying(front: usize, tick: u32) -> impl Iterator<Item = Block> {
    let (foot, side) = (FRONTS[front], (FRONT.1 - DOOR.1) / 2.0);
    let post = |way: f32| (way * (DOOR.1 + side), foot - FRONT.0 / 2.0, side, FRONT.0 / 2.0);
    let above = (FRONT.0 - DOOR.0) / 2.0;
    let pieces = [post(-1.0), post(1.0), (0.0, foot - DOOR.0 - above, DOOR.1, above)];
    pieces.into_iter().filter(move |_| fallen(front, tick) >= DOWN_FLAT)
}

/// Everything solid that cars and people go around, and how high it is.
fn boards(road: Road, tick: u32) -> impl Iterator<Item = (Block, f32)> {
    let fronts = (0..FRONTS.len()).filter(move |_| road == Road::MovieStudio).flat_map(move |i| lying(i, tick)).map(|b| (b, FLAT));
    let lot = meet::solids(road).map(|b| ((b.x, b.s, b.half_width, b.half_length), b.high));
    fronts.chain(lot)
}

/// The same with what stops only cars.
fn walls(road: Road, tick: u32) -> impl Iterator<Item = (Block, f32)> {
    let gates = meet::gates(road).iter().map(|b| ((b.x, b.s, b.half_width, b.half_length), b.high));
    boards(road, tick).chain(gates)
}

/// Whether the side of a block that somebody at this place would leave it by is closed by the next one. Two pieces of
/// a wall would hand a car on to each other there, until it is through.
fn is_shut((x, s, wide, long): Block, at: (f32, f32), y: f32, way: (f32, f32), mut all: impl Iterator<Item = (Block, f32)>) -> bool {
    let p = if way.0.abs() > way.1.abs() {
        (x + (wide + SEAM) * way.0.sign(), at.1.clamp(s - long + 0.01, s + long - 0.01))
    } else {
        (at.0.clamp(x - wide + 0.01, x + wide - 0.01), s + (long + SEAM) * way.1.sign())
    };
    all.any(|((x, s, wide, long), high)| y < high && (p.0 - x).abs() < wide && (p.1 - s).abs() < long)
}

/// What something finds in its way that goes through a front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Through {
    Door,
    Wood,
}

/// Whether something as high as `y` ran into one of the fronts during this step, on its way from `from` to `to`, or was
/// hit by it. `room` is what it needs on either side to fit through the door.
pub fn meets(front: usize, x: f32, y: f32, (from, to): (f32, f32), room: f32, tick: u32) -> Option<Through> {
    if x.abs() > FRONT.1 + room * 0.5 {
        return None;
    }
    // How far in front of its foot it is at that height. Higher up than it reaches there is nothing, and see `lying`.
    let out = |tick: u32| {
        let angle = fallen(front, tick);
        (angle < DOWN_FLAT && y < FRONT.0 * angle.cosine()).then(|| y * angle.tangent())
    };
    let (before, now) = (out(tick.saturating_sub(1))?, out(tick)?);
    let (was, is) = (FRONTS[front] - from, FRONTS[front] - to);
    if (was > before) == (is > now) {
        return None;
    }
    let up = y / fallen(front, tick).cosine();
    Some(if x.abs() < DOOR.1 - room && up < DOOR.0 { Through::Door } else { Through::Wood })
}

// --------------------------------------------------------------------- Feet

/// The feet of the mole, which it stamps one after the other: across, the left one and the right one as one drives,
/// and along. Neither gets as far as the lanes with traffic.
pub const FEET: [(f32, f32); 2] = [(-1.4, 1295.0), (1.4, 1311.0)];
pub const FOOT: f32 = 2.3;
/// How high it lifts them.
pub const LIFT: f32 = 6.0;
/// Steps from one stamp to the next, how long the foot stays down, and for how long it comes down.
const STAMPS: u32 = 5 * TICK_RATE;
const DOWN: u32 = 3 * TICK_RATE / 2;
const DROPS: u32 = TICK_RATE / 4;
const RAISES: u32 = TICK_RATE;
/// The other foot is this much later.
const STRIDE: u32 = TICK_RATE;
/// It shakes everything that is closer than this (m).
const QUAKE: f32 = 16.0;
/// Under a foot this long before it comes down, it pays.
const JUST: u32 = TICK_RATE;
/// Lower than this, a foot is in the way.
const CLEARS: f32 = 1.7;

/// Steps since a foot last came down.
pub fn since_stamp(foot: usize, tick: u32) -> u32 {
    (tick + STAMPS - foot as u32 * STRIDE) % STAMPS
}

/// How high one of the feet is.
pub fn foot_at(foot: usize, tick: u32) -> f32 {
    let t = since_stamp(foot, tick);
    if t < DOWN {
        0.0
    } else if t < DOWN + RAISES {
        let up = (t - DOWN) as f32 / RAISES as f32;
        LIFT * up * up * (3.0 - 2.0 * up)
    } else if t < STAMPS - DROPS {
        LIFT
    } else {
        let left = (STAMPS - t) as f32 / DROPS as f32;
        LIFT * (1.0 - (1.0 - left).squared())
    }
}

/// How hard the ground shakes at this very step: 0..1.
fn quake(s: f32, tick: u32) -> f32 {
    let now = (0..FEET.len()).filter(|&i| since_stamp(i, tick) == 0);
    now.map(|i| 1.0 - (s - FEET[i].1).abs() / QUAKE).fold(0.0, f32::max)
}

// -------------------------------------------------------------------- Stars

/// Paper stars across the middle of the road, to burst through.
pub const STARS: [f32; 3] = [2640.0, 2705.0, 2770.0];
pub const STAR: f32 = 3.4;

// -------------------------------------------------------------------- World

/// Traffic with a color from here on works for the studio, and looks like it.
pub const PROP: u32 = 1000;

/// What pays on a film set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trick {
    /// Through the door of a front, while that was not lying down.
    Door,
    /// Under a foot just before it came down.
    Foot,
    Star,
    /// Close past a suitcase on the belt.
    CarryOn,
    /// Between the wheels of the jet as it lifts off.
    Wingman,
}

/// What the bot should keep clear of: across, along, half as wide, half as long.
pub(crate) type Block = (f32, f32, f32, f32);

/// What will be in the middle of the road when somebody gets there from `s` at this speed, and whether it is solid.
/// For the bot's plans.
pub(crate) fn in_way(s: f32, speed: f32, way: f32, tick: u32) -> impl Iterator<Item = (Block, bool)> {
    let when = move |at: f32| {
        let left = (at - s) * way;
        (-4.0..260.0).contains(&left).then(|| tick + (left.max(0.0) / speed.max(4.0) * TICK_RATE as f32) as u32)
    };
    // One that may be down before it is behind them is in the way as a whole. The door of any other is open.
    let falls = move |i: usize| {
        let over = [0.0, FRONT.0 / 2.0, FRONT.0].map(|d| when(FRONTS[i] - d));
        over.into_iter().flatten().any(|t| [t.saturating_sub(60), t, t + 60].iter().any(|t| fallen(i, *t) >= DOWN_FLAT))
    };
    let near = (0..FRONTS.len()).filter(move |&i| when(FRONTS[i]).is_some());
    let fronts = near.flat_map(move |i| {
        let half = (FRONT.1 - DOOR.1) / 2.0;
        let post = |side: f32| ((side * (DOOR.1 + half), FRONTS[i] - 1.0, half, 1.0), false);
        let flat = ((0.0, FRONTS[i] - FRONT.0 / 2.0, FRONT.1, FRONT.0 / 2.0), true);
        if falls(i) { [Some(flat), None] } else { [Some(post(-1.0)), Some(post(1.0))] }
    });
    let feet = (0..FEET.len()).filter(move |&i| {
        when(FEET[i].1).is_some_and(|t| [t.saturating_sub(50), t, t + 50].iter().any(|t| foot_at(i, *t) < CLEARS + 0.5))
    });
    fronts.flatten().chain(feet.map(|i| ((FEET[i].0, FEET[i].1, FOOT, FOOT), false)))
}

impl World {
    /// Takes the traffic out of the middle of the road, where the films are made.
    pub(crate) fn open_studio(&mut self) {
        self.keep_traffic(|v| v.x.abs() > FILM_LANE);
        Arc::make_mut(&mut self.traffic.vehicles).iter_mut().for_each(|v| v.color = PROP + v.color % PROP);
        self.quarry = Some(quarry::Flight::default());
        self.hold_traffic(GRID + 30.0, GRID - ROW - 14.0);
        self.refresh_ahead();
    }

    /// Takes everybody else out of the traffic, before play starts. The players' own cars always stay.
    pub(crate) fn keep_traffic(&mut self, stays: impl Fn(&Vehicle) -> bool) {
        let vehicles: Vec<Vehicle> =
            self.traffic.vehicles.iter().filter(|v| matches!(v.kind, Kind::Own(_)) || stays(v)).copied().collect();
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
    }

    /// The player's car among the things on the sets, after a step that began at `before`.
    pub(crate) fn play_part(&mut self, before: f32, events: &mut Vec<Event>) {
        if self.road != Road::MovieStudio || self.car.fall.y < 0.0 {
            return;
        }
        let (half_width, half_length) = self.car.extent(&self.car.kind.spec());
        let (x, y) = (self.car.x, self.car.fall.y);
        let (step, on) = ((before, self.car.s), self.car.velocity_s());
        if x.abs() < STAR && y < 2.0 * STAR && STARS.iter().any(|s| step.0 < *s && step.1 >= *s) {
            self.boost = (self.boost + 0.2).min(1.0);
            self.perform(Trick::Star, 60.0, events);
        }
        // The nose gets there first.
        let nose = half_length * on.sign();
        for i in 0..FRONTS.len() {
            match meets(i, x, y + 1.0, (step.0 + nose, step.1 + nose), half_width, self.tick) {
                Some(Through::Door) if on > 12.0 => {
                    let falling = fallen(i, self.tick) > 0.15;
                    self.boost = (self.boost + 0.1).min(1.0);
                    self.perform(Trick::Door, if falling { 450.0 } else { 200.0 }, events);
                }
                Some(Through::Wood) => {
                    self.slow_down(WOOD.0);
                    self.miss_out();
                    events.push(Event::Bump(5.0));
                }
                _ => {}
            }
        }
        for (i, foot) in FEET.into_iter().enumerate() {
            let (high, off) = (foot_at(i, self.tick), (x - foot.0, self.car.s - foot.1));
            if step.0 < foot.1 && step.1 >= foot.1 && off.0.abs() < FOOT && high > CLEARS {
                let left = STAMPS - since_stamp(i, self.tick);
                if left < JUST {
                    self.perform(Trick::Foot, 200.0 + 300.0 * (1.0 - left as f32 / JUST as f32), events);
                }
            }
            let inside = FOOT + half_width - off.0.long_side((off.1.abs() - half_length + half_width).max(0.0));
            if high < CLEARS && y < 2.5 && inside > 0.0 {
                // Rubber gives way, and lets one out at the side.
                let side = if off.0 < 0.0 { -1.0 } else { 1.0 };
                self.car.x += side * inside.min(0.1);
                if self.touched <= 0.0 {
                    self.slow_down(0.3);
                    events.push(Event::Bump(7.0));
                }
                self.miss_out();
            }
        }
        let shaken = quake(self.car.s, self.tick);
        if shaken > 0.0 && y < self.road.floor(x, self.car.s) + 0.05 {
            self.car.fall.y += 0.13;
            self.car.fall.rise = self.car.fall.rise.max(0.0) + 0.8 + 1.4 * shaken;
        }
    }

    /// The player's car against the fronts that lie in the road, and what stands about at a meet. All of it is as solid as a wall.
    pub(crate) fn off_boards(&mut self) -> Option<Blow> {
        // Flying over what is at the street too, so before anything asks how high it is.
        let mut mine = self.car.body();
        let inside = meet::off_street(self.road, (mine.s, mine.vs), 0.0);
        if inside.0 != mine.s {
            (mine.s, mine.vs) = inside;
            self.car.take(&mine);
        }
        if !(-0.1..100.0).contains(&self.car.fall.y) {
            return None;
        }
        let mut worst: Option<Blow> = None;
        let (road, tick) = (self.road, self.tick);
        for ((x, s, half_width, half_length), high) in walls(road, tick) {
            let (dx, ds) = ((self.car.x - x).abs() - half_width, (self.car.s - s).abs() - half_length);
            if dx.max(ds) > 14.0 || self.car.fall.y >= high {
                continue;
            }
            let mut mine = self.car.body();
            let before = (mine.vx, mine.vs);
            let mut board = Body { x, s, y: mine.y, yaw: 0.0, vx: 0.0, vs: 0.0, spin: 0.0, half_width, half_length, mass: 1e5 };
            let solid = Solid::of(self.car.kind, &mine, self.car.balance().lean, true);
            let shut = |n: (f32, f32)| is_shut((x, s, half_width, half_length), (mine.x, mine.s), mine.y, (-n.0, -n.1), walls(road, tick));
            let Some(contact) = solid.meets_beside(&Solid::of(CarKind::Coupe, &board, 0.0, false), shut) else { continue };
            // Whoever is caught under one slides out from there.
            let push = mine.collide(&mut board, Contact { depth: contact.depth.min(LET_OUT), ..contact });
            self.car.take(&mine);
            self.car.jolt_on_road((mine.vx - before.0, mine.vs - before.1), high.min(1.0));
            let blow = Blow::on(&mine, push / mine.mass, contact.at, contact.normal);
            if worst.is_none_or(|w| w.lost < blow.lost) {
                worst = Some(blow);
            }
        }
        worst
    }

    /// Cars at a meet with nobody in them stop at the same things, whether they were left rolling or somebody pushes them.
    pub(crate) fn keep_empty_off_boards(&mut self) {
        if !self.is_meet() {
            return;
        }
        let (road, tick) = (self.road, self.tick);
        for i in 0..self.loose.len() {
            let mut b = self.loose[i].body;
            (b.s, b.vs) = meet::off_street(road, (b.s, b.vs), 0.0);
            self.loose[i].body = b;
            // One that came down on the hedge at the street stands still, too, and has to get out of it. The longest
            // is 15 m long.
            let still = b.vx.long_side(b.vs) < 0.01 && meet::off_street(road, (b.s, 0.0), 8.5).0 == b.s;
            if self.loose[i].is_gone() || still {
                continue;
            }
            for ((x, s, half_width, half_length), high) in walls(road, tick) {
                if ((b.x - x).abs() - half_width).max((b.s - s).abs() - half_length) > 14.0 || b.y >= high {
                    continue;
                }
                let mut board = Body { x, s, y: b.y, yaw: 0.0, vx: 0.0, vs: 0.0, spin: 0.0, half_width, half_length, mass: 1e5 };
                let shut = |n: (f32, f32)| is_shut((x, s, half_width, half_length), (b.x, b.s), b.y, (-n.0, -n.1), walls(road, tick));
                let solid = self.solid(self.loose[i].vehicle as usize, &b);
                let Some(contact) = solid.meets_beside(&Solid::of(CarKind::Coupe, &board, 0.0, false), shut) else { continue };
                b.collide(&mut board, Contact { depth: contact.depth.min(LET_OUT), ..contact });
            }
            self.loose[i].body = b;
        }
    }

    pub(crate) fn slow_down(&mut self, share: f32) {
        let mut body = self.car.body();
        (body.vx, body.vs) = (body.vx * (1.0 - share), body.vs * (1.0 - share));
        self.car.take(&body);
    }

    /// Whoever touched something gets nothing for driving well.
    pub(crate) fn miss_out(&mut self) {
        self.end_combo();
        self.drop_drift();
        self.touched = 0.6;
    }

    pub(crate) fn perform(&mut self, trick: Trick, points: f32, events: &mut Vec<Event>) {
        if self.crashed > 0.0 || self.phase != Phase::Playing {
            return;
        }
        self.combo += 1;
        self.combo_left = COMBO_SECONDS;
        let points = points * self.streak();
        events.push(Event::Stunt(trick, points));
        self.earn(points, events);
    }
}

// --------------------------------------------------------------------- Ball

/// The same for somebody on foot, who can't climb them.
pub(crate) fn keep_off_boards(w: &mut Walker, road: Road, tick: u32) {
    for ((x, s, wide, long), high) in boards(road, tick) {
        if w.y >= high {
            continue;
        }
        let (dx, ds) = (w.x - x, w.s - s);
        let inside = (wide + GIRTH - dx.abs(), long + GIRTH - ds.abs());
        if inside.0 <= 0.0 || inside.1 <= 0.0 {
            continue;
        }
        if inside.0 < inside.1 {
            w.x += dx.sign() * inside.0.min(LET_OUT);
            w.vx = 0.0;
        } else {
            w.s += ds.sign() * inside.1.min(LET_OUT);
            w.vs = 0.0;
        }
    }
}

/// One step of a ball among the things on the sets, after it has moved from `before`. Tells how hard it hit any.
pub(crate) fn strike(ball: &mut Ball, before: Vec3, tick: u32) -> f32 {
    if ball.teed {
        return 0.0;
    }
    let mut force = 0.0_f32;
    for i in 0..FRONTS.len() {
        let low = (ball.pos.y - BALL_RADIUS).max(0.0) + 1.0;
        if meets(i, ball.pos.x, low, (before.s, ball.pos.s), BALL_RADIUS * 0.5, tick) == Some(Through::Wood) {
            force = force.max(ball.vel.s.abs() * WOOD.1);
            ball.vel.s *= 1.0 - WOOD.1;
        }
        // Off the edge of one that lies there, or over the top of it.
        for (x, s, wide, long) in lying(i, tick) {
            let p = ball.pos;
            let d = (p.x - p.x.clamp(x - wide, x + wide), p.y - p.y.clamp(0.0, FLAT), p.s - p.s.clamp(s - long, s + long));
            let far = (d.0 * d.0 + d.1 * d.1 + d.2 * d.2).sqrt();
            if far >= BALL_RADIUS {
                continue;
            }
            let n = if far > 1e-3 { (d.0 / far, d.1 / far, d.2 / far) } else { (0.0, 1.0, 0.0) };
            let out = BALL_RADIUS - far;
            ball.pos = Vec3 { x: p.x + n.0 * out, y: p.y + n.1 * out, s: p.s + n.2 * out };
            let meeting = -(ball.vel.x * n.0 + ball.vel.y * n.1 + ball.vel.s * n.2);
            if meeting > 0.0 {
                let j = meeting * if meeting > 2.0 { 1.45 } else { 1.0 };
                ball.vel = Vec3 { x: ball.vel.x + n.0 * j, y: ball.vel.y + n.1 * j, s: ball.vel.s + n.2 * j };
                force = force.max(meeting);
            }
        }
    }
    for i in 0..FEET.len() {
        let (dx, ds) = (ball.pos.x - FEET[i].0, ball.pos.s - FEET[i].1);
        let far = dx.long_side(ds);
        let inside = FOOT + BALL_RADIUS - far;
        if inside > 0.0 && ball.pos.y - BALL_RADIUS < 2.5 && foot_at(i, tick) < 2.0 * BALL_RADIUS {
            // Never straight back or on, or it would lie there until the next stamp.
            let n = if far > 0.1 { (dx / far, ds / far) } else { (1.0, 0.0) };
            (ball.pos.x, ball.pos.s) = (ball.pos.x + n.0 * inside.min(0.15), ball.pos.s + n.1 * inside.min(0.15));
            let meeting = -(ball.vel.x * n.0 + ball.vel.s * n.1);
            if meeting > 0.0 {
                ball.vel.x += n.0 * meeting * 1.7;
                ball.vel.s += n.1 * meeting * 1.7;
                force = force.max(meeting);
            }
            let side = if dx < 0.0 { -1.0 } else { 1.0 };
            ball.vel.x = side * (ball.vel.x * side).max(6.0);
        }
    }
    let shaken = quake(ball.pos.s, tick);
    if shaken > 0.0 && ball.pos.y < BALL_RADIUS + 0.03 {
        ball.pos.y += 0.05;
        ball.vel.y = 3.0 + 4.0 * shaken;
    }
    force
}

/// Whether a ball is where `roll` has to know about a ramp.
pub(crate) fn is_by_ramp(road: Road, s: f32) -> bool {
    road.ramps().iter().any(|r| s > r.lip - r.long - 1.0 && s < r.lip + r.back + 1.0)
}

/// One step of a ball on a ramp, over it or beside it. There is no bend at any of them.
pub(crate) fn roll(road: Road, ball: &mut Ball, dt: f32) -> BallEvent {
    let mut event = BallEvent::None;
    if ball.teed {
        return event;
    }
    // Less for a ball that is light, as everywhere else.
    let gravity = ball.gravity(road);
    let (pos, vel) = (&mut ball.pos, &mut ball.vel);
    let low = |x: f32, s: f32| floor(road, x, s) + BALL_RADIUS;
    let (dx, ds) = slope(road, pos.x, pos.s);
    let grounded = pos.y <= low(pos.x, pos.s) + 0.03 && (vel.y - dx * vel.x - ds * vel.s).abs() < 0.5;
    let slowdown = if grounded { ROLL_SLOWDOWN } else { AIR_SLOWDOWN } * dt;
    vel.s -= vel.s.clamp(-slowdown, slowdown);
    if grounded {
        // Beside the ramps of the film studio it is level.
        vel.s -= GRAVITY * (road.climb(pos.s) + ds) * dt;
        vel.x -= GRAVITY * dx * dt;
        vel.x *= (-0.9 * dt).exponential();
        if vel.s.abs() < 10.0 {
            vel.x += (((GUTTER - pos.x) * 3.0).clamp(-4.0, 4.0) - vel.x * 0.8) * dt;
        }
    } else {
        vel.y -= gravity * dt;
    }
    vel.x += ball.curl * dt;
    ball.curl *= 1.0 - 0.9 * dt;
    (pos.x, pos.y, pos.s) = (pos.x + vel.x * dt, pos.y + vel.y * dt, pos.s + vel.s * dt);
    let ground = low(pos.x, pos.s);
    let (dx, ds) = slope(road, pos.x, pos.s);
    let climb = dx * vel.x + ds * vel.s;
    let drop = vel.y - climb;
    if pos.y <= ground {
        pos.y = ground;
        vel.y = if drop < -3.0 { climb - drop * 0.45 } else { climb };
    } else if grounded && pos.y < ground + 0.03 && drop < 1.0 {
        (pos.y, vel.y) = (ground, climb);
    }
    let edge = HALF_ROAD - BALL_RADIUS;
    if pos.x.abs() > edge {
        pos.x = pos.x.clamp(-edge, edge);
        ball.curl = 0.0;
        if vel.x * pos.x > 0.0 {
            if vel.x.abs() > 2.0 {
                event = BallEvent::Barrier;
            }
            vel.x *= -0.6;
        }
    }
    event
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever sees a way through has to have one: past the fronts and the feet there is always the ordinary road, and
    /// in the middle there is one that is open for long enough to be planned.
    #[test]
    fn the_middle_of_the_road_opens_up() {
        for i in 0..FRONTS.len() {
            let open = (0..4800).filter(|&t| fallen(i, t) > 1.45).count();
            assert!(open > 1500, "front {i} lies down for {open} of 4800 steps");
        }
        let both = (0..4800).filter(|&t| (0..2).all(|i| foot_at(i, t) > CLEARS)).count();
        assert!(both > 1500, "both feet are up for {both} of 4800 steps");
    }

    /// One that lies in the road stops whoever drives into it, and lets nobody be stuck in it.
    #[test]
    fn a_front_that_lies_down_is_in_the_way() {
        let down = STANDS + FALLS + 10;
        let drive = |x: f32, s: f32, speed: f32| {
            let mut w = World::new(1, 100.0).with_road(Road::MovieStudio);
            w.phase = Phase::Playing;
            w.keep_traffic(|_| false);
            w.car = Car { x, s, speed, ..Car::new(CarKind::Coupe) };
            w.tick = down;
            for _ in 0..TICK_RATE * 2 {
                w.step(Input { throttle: 0.3, ..Input::default() }, &mut Vec::new());
            }
            w.car
        };
        let near = FRONTS[0] - FRONT.0;
        for x in [-2.8, 0.0, 2.8] {
            let car = drive(x, near - 12.0, 9.0);
            assert!(car.s < near, "from {x} it got to {} m", car.s);
        }
        assert!(drive(7.0, near - 12.0, 9.0).s > near, "there is a way around it");
        // In the hole of the door one drives on.
        assert!(drive(0.0, FRONTS[0] - 2.6, 0.0).s > FRONTS[0] - 2.0);
    }

    /// A light ball stays up longer, also where there is a ramp under it.
    #[test]
    fn a_light_ball_is_light_over_a_ramp() {
        let fall = |moon: bool| {
            let mut ball = Ball { teed: false, moon, ..Ball::resting_at(0.0, RAMPS[1].lip - 10.0) };
            ball.pos.y = 20.0;
            (0..TICK_RATE / 2).for_each(|_| _ = roll(Road::MovieStudio, &mut ball, DT));
            20.0 - ball.pos.y
        };
        assert!(fall(true) < 0.45 * fall(false), "{} m and {} m", fall(true), fall(false));
    }

    /// Through the open door, and through the wood beside it.
    #[test]
    fn a_door_is_open_and_plywood_is_not() {
        let goes = |x: f32, tick: u32| meets(0, x, 1.0, (FRONTS[0] - 0.1, FRONTS[0] + 0.1), 0.9, tick);
        assert_eq!(goes(0.0, 10), Some(Through::Door));
        assert_eq!(goes(2.5, 10), Some(Through::Wood));
        assert_eq!(goes(5.55, 10), None);
        assert_eq!(goes(2.5, STANDS + FALLS + 10), None);
        // One that falls on whoever waits under it.
        let falls = |x: f32| (STANDS..STANDS + FALLS).find_map(|t| meets(0, x, 1.0, (FRONTS[0] - 3.0, FRONTS[0] - 3.0), 0.9, t));
        assert_eq!(falls(0.0), Some(Through::Door));
        assert_eq!(falls(3.0), Some(Through::Wood));
    }
}
