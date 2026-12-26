//! Getaway: one player has robbed something, and all the others are the police.
//!
//! The robber starts a little ahead, with five bags in the trunk. After a while a van comes for them:
//! whoever pulls up beside it is away. So is whoever is still free when time is up, with less of the
//! loot. The police have to keep close to somebody who has nearly stopped, for as long as it takes to
//! read them their rights.
//!
//! Every player still drives in a world of their own. What this file calls a `Case` is the referee:
//! it only looks at where everybody is, and the server is the one that asks it. A `World` just knows
//! what it has been told, in its `Chase`.

use crate::{exact::Exact, *};

/// Bags in the trunk at the start.
pub const BAGS: u8 = 5;
/// Steps after go until the van comes for a robber with one, two or three of the police behind, and until
/// it is all over. Fewer of them have it harder, so they get more time and more room for it.
pub const VAN_AT: [u32; 3] = [72 * TICK_RATE, 62 * TICK_RATE, 55 * TICK_RATE];
pub const ROUND: u32 = 130 * TICK_RATE;
/// The robber's place on the grid. The police fill the others.
pub const ROBBER: usize = 0;
/// How far ahead of the police the robber starts.
const LEAD: f32 = 70.0;
/// The road is closed here, at both ends.
pub const ENDS: (f32, f32) = (-245.0, COURSE_LENGTH + 60.0);

/// Whoever is slower than this has as good as stopped.
const SLOW: [f32; 3] = [10.0, 7.0, 6.0];
/// With police on two sides this is slow enough.
const BOXED: f32 = 17.0;
/// How near the police have to be for that, between the middles of the cars.
pub const NEAR: f32 = 13.0;
const NEAR_ALONE: f32 = 17.0;
const TOUCHING: f32 = 8.0;
/// Seconds it takes them to fill the bar, and it to empty again.
const RIGHTS: [f32; 3] = [1.7, 2.1, 2.6];
const FORGET: f32 = 3.0;
/// The police see this far, and get a tip over the radio this often about somebody they don't see.
pub const SIGHT: f32 = 230.0;
const TIP: u32 = 9 * TICK_RATE;
/// Steps for which nobody knows what somebody drives who has just swapped cars. It works less well
/// every time, and not at all with the police this close.
const UNKNOWN: [u32; 4] = [10 * TICK_RATE, 7 * TICK_RATE, 4 * TICK_RATE, 2 * TICK_RATE];
pub const WATCHED: f32 = 55.0;
/// A hit that changes the robber's speed by this much costs a bag, though not two at once.
pub const HARD: f32 = 5.5;
const HOLDS_ON: u32 = 3 * TICK_RATE;
/// The police can only take credit for a crash this near to them.
const CHASED: f32 = 60.0;
/// The place to pull up at, half of its length and its inner edge, and how slow that has to be.
pub const VAN_X: f32 = 11.7;
const VAN_ROOM: (f32, f32) = (13.0, 5.5);
pub const PULL_UP: f32 = 11.0;
/// The van comes at least this far from the robber.
const VAN_FAR: f32 = 700.0;
/// How fast everybody goes on after a crash.
pub(crate) const AFTER_CRASH: f32 = 26.0;
/// Spikes land this far in front of the robber, and are swept up again after this long.
const SPIKES_AHEAD: f32 = 260.0;
const SPIKES_STAY: u32 = 14 * TICK_RATE;
/// They can't be called straight away.
pub const SPIKES_AT: u32 = 12 * TICK_RATE;
/// They reach this far past the middle of the road.
const SPIKES_OVER: f32 = 1.0;

/// Points. The robber's are for seconds, for bags in the van or in hand, and for the van itself.
const PER_SECOND: f32 = 1.0;
const BAG_AWAY: u32 = 30;
const BAG_KEPT: u32 = 15;
const VAN: u32 = 50;
/// The police's: a bust for those at it and those on their way, a bag, and seconds spent near.
const BUST: u32 = 100;
const HELPED: u32 = 60;
const BAG_LOST: u32 = 25;
const CLOSE: f32 = 40.0;
const MOST_CLOSE: f32 = 50.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Busted,
    /// Reached the van.
    Away,
    /// Nobody got them in time.
    Outlasted,
    /// The robber left the game.
    Gone,
}

/// A row of spikes across one half of the road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spikes {
    pub s: f32,
    /// -1 for the left half.
    pub side: f32,
    /// The step at which they were put down.
    pub since: u32,
    /// Somebody has been through them. They are no good after that.
    pub used: bool,
}

impl Spikes {
    /// Whether whoever goes from one place to another drives over them.
    fn gets(&self, from: f32, to: (f32, f32)) -> bool {
        !self.used && (from - self.s) * (to.1 - self.s) <= 0.0 && from != to.1 && to.0 * self.side > -SPIKES_OVER
    }
}

/// What everybody is told about the chase, and all that a world knows about it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chase {
    /// The number of the player who did it.
    pub robber: u8,
    /// 0 to 1: busted when it is full.
    pub bar: f32,
    pub bags: u8,
    /// Where the police believe the robber to be, `(x, s)`. That is right as long as somebody sees them.
    pub place: (f32, f32),
    pub in_sight: bool,
    /// Until this step nobody knows what the robber drives.
    pub unknown: u32,
    /// Where the van stands.
    pub van: Option<f32>,
    pub spikes: Option<Spikes>,
    /// The police have some left.
    pub can_spike: bool,
    pub ending: Option<Ending>,
    /// Of this round, by place on the grid.
    pub points: [u16; PLAYERS],
    /// Our own: which way we went before the last crash, 1 is down the road.
    pub way: f32,
}

impl Default for Chase {
    fn default() -> Self {
        Self {
            robber: 0,
            bar: 0.0,
            bags: BAGS,
            place: grid(ROBBER),
            in_sight: true,
            unknown: 0,
            van: None,
            spikes: None,
            can_spike: true,
            ending: None,
            points: [0; PLAYERS],
            way: 1.0,
        }
    }
}

/// Where each player starts: the robber by themselves, and the police side by side behind them.
pub fn grid(slot: usize) -> (f32, f32) {
    if slot == ROBBER { (lane_x(4), GRID + LEAD) } else { (lane_x(3 + (slot - 1) % 3), GRID - ((slot - 1) / 3) as f32 * ROW) }
}

/// Somebody in the chase, as the referee sees them.
#[derive(Clone, Copy, Debug)]
pub struct Someone {
    pub slot: u8,
    pub body: Body,
    pub on_foot: bool,
    /// The vehicle they drive.
    pub ride: u32,
    /// In the middle of a crash.
    pub crashed: bool,
    /// Nothing was heard of them for a while. Or whoever is about to be caught would go quiet, and be far away later.
    pub silent: bool,
}

fn apart(a: &Body, b: &Body) -> f32 {
    (a.x - b.x).long_side(a.s - b.s)
}

/// One round, as the referee keeps it.
#[derive(Clone, Debug)]
pub struct Case {
    pub chase: Chase,
    seed: u32,
    /// The step up to which it has been looked at, and where the robber was then.
    tick: u32,
    last: Option<(Someone, f32)>,
    /// Steps of the last tip, and of the last bag.
    tip: u32,
    dropped: u32,
    swaps: usize,
    /// By place on the grid.
    points: [f32; PLAYERS],
    close: [f32; PLAYERS],
    /// How it ended for everybody, in whole points.
    paid: Option<[u32; PLAYERS]>,
}

impl Case {
    pub fn new(seed: u32) -> Self {
        Self {
            chase: Chase::default(),
            seed,
            tick: GO_TICK,
            last: None,
            tip: GO_TICK,
            dropped: 0,
            swaps: 0,
            points: [0.0; PLAYERS],
            close: [0.0; PLAYERS],
            paid: None,
        }
    }

    /// Whole points by place on the grid, so far.
    pub fn points(&self) -> [u32; PLAYERS] {
        self.paid.unwrap_or(self.points.map(|p| p as u32))
    }

    /// Looks at everybody as they are at this step. `robber` is None once they have left for good.
    pub fn look(&mut self, tick: u32, robber: Option<Someone>, police: &[Someone]) {
        self.judge(tick, robber, police);
        self.chase.points = self.points().map(|p| p.min(u32::from(u16::MAX)) as u16);
    }

    fn judge(&mut self, tick: u32, robber: Option<Someone>, police: &[Someone]) {
        if tick <= self.tick || self.chase.ending.is_some() {
            return;
        }
        let steps = tick - self.tick;
        let seconds = steps as f32 * DT;
        self.tick = tick;
        let Some(robber) = robber else { return self.end(Ending::Gone, None, police) };
        let me = robber.body;
        let nearest = police.iter().map(|p| apart(&p.body, &me)).fold(f32::MAX, f32::min);
        let before = self.last.replace((robber, me.s));

        if let Some((old, s)) = before {
            if !robber.on_foot && robber.ride != old.ride {
                self.swapped(tick, nearest);
            }
            if robber.crashed && !old.crashed {
                let by = police.iter().min_by(|a, b| apart(&a.body, &me).order(&apart(&b.body, &me)));
                self.spill(tick, by.filter(|_| nearest < CHASED).map(|p| p.slot));
            }
            if let Some(mut spikes) = self.chase.spikes {
                if !robber.on_foot && spikes.gets(s, (me.x, me.s)) {
                    spikes.used = true;
                    self.chase.spikes = Some(spikes);
                    self.spill(tick, None);
                }
            }
        }
        if self.chase.spikes.is_some_and(|s| tick > s.since + SPIKES_STAY) {
            self.chase.spikes = None;
        }

        let known = tick >= self.chase.unknown;
        self.chase.in_sight = known && nearest < SIGHT;
        if self.chase.in_sight || known && tick >= self.tip + TIP {
            (self.chase.place, self.tip) = ((me.x, me.s), tick);
        }

        self.chase.bar = (self.chase.bar + self.grip(&robber, police) * seconds).clamp(0.0, 1.0);
        self.points[ROBBER] += PER_SECOND * seconds;
        for p in police.iter().filter(|p| apart(&p.body, &me) < CLOSE) {
            let slot = p.slot as usize % PLAYERS;
            let more = seconds.min(MOST_CLOSE - self.close[slot]);
            self.close[slot] += more;
            self.points[slot] += more;
        }

        if self.chase.van.is_none() && tick >= GO_TICK + VAN_AT[Self::many(police)] {
            self.chase.van = Some(self.van_for(me.s, police));
        }
        if self.chase.bar >= 1.0 {
            self.end(Ending::Busted, Some(&me), police);
        } else if self.is_at_van(&me) {
            self.end(Ending::Away, Some(&me), police);
        } else if tick >= GO_TICK + ROUND {
            self.end(Ending::Outlasted, Some(&me), police);
        }
    }

    /// How many of the police there are, as a place in the lists above.
    fn many(police: &[Someone]) -> usize {
        police.len().clamp(1, 3) - 1
    }

    /// How fast the bar fills just now, per second, or empties.
    fn grip(&self, robber: &Someone, police: &[Someone]) -> f32 {
        let me = &robber.body;
        let pace = me.vx.long_side(me.vs);
        let many = Self::many(police);
        let (rights, slow, near) = (RIGHTS[many], SLOW[many], if many == 0 { NEAR_ALONE } else { NEAR });
        let within = |far: f32| police.iter().filter(|p| apart(&p.body, me) < far).count();
        if robber.silent {
            return 1.0 / rights;
        }
        // Whoever they don't recognize isn't arrested either.
        if self.tick < self.chase.unknown {
            return -1.0 / FORGET;
        }
        if within(near) > 0 && (robber.on_foot || pace < slow) {
            1.0 / rights
        } else if within(TOUCHING) > 1 && pace < BOXED {
            0.5 / rights
        } else {
            -1.0 / FORGET
        }
    }

    fn is_at_van(&self, me: &Body) -> bool {
        let slow = me.vx.long_side(me.vs) < PULL_UP;
        self.chase.van.is_some_and(|s| slow && (me.s - s).abs() < VAN_ROOM.0 && me.x > VAN_X - VAN_ROOM.1)
    }

    /// Somewhere that takes the robber a while, and where the police aren't all waiting already.
    fn van_for(&self, robber: f32, police: &[Someone]) -> f32 {
        let far = |s: f32| (s - robber).abs();
        let guard = |s: f32| police.iter().map(|p| (p.body.s - s).abs()).fold(f32::MAX, f32::min).min(500.0);
        let whim = |i: u32| ((self.seed ^ i.wrapping_mul(0x9e37_79b9)).wrapping_mul(0x2c1b_3c6d) >> 20) as f32 * 0.1;
        let places = (0..14).map(|i| (i, 250.0 + 180.0 * i as f32)).filter(|(_, s)| (VAN_FAR..1700.0).contains(&far(*s)));
        places.max_by(|a, b| (guard(a.1) + whim(a.0)).order(&(guard(b.1) + whim(b.0)))).map_or(1500.0, |p| p.1)
    }

    /// In another car than before.
    fn swapped(&mut self, tick: u32, nearest: f32) {
        if nearest < WATCHED {
            return;
        }
        self.chase.unknown = tick + UNKNOWN[self.swaps.min(UNKNOWN.len() - 1)];
        self.swaps += 1;
    }

    /// Somebody of the police hit the robber, and changed their speed by so much.
    pub fn knocked(&mut self, tick: u32, by: u8, hard: f32) {
        if hard >= HARD {
            self.spill(tick, Some(by));
        }
    }

    fn spill(&mut self, tick: u32, by: Option<u8>) {
        if self.chase.bags == 0 || self.chase.ending.is_some() || self.dropped > 0 && tick < self.dropped + HOLDS_ON {
            return;
        }
        self.chase.bags -= 1;
        self.dropped = tick;
        if let Some(points) = by.and_then(|slot| self.points.get_mut(slot as usize)) {
            *points += BAG_LOST as f32;
        }
    }

    /// Somebody of the police asks for spikes. They land in front of the robber, on their side of the road.
    pub fn spike(&mut self, tick: u32) -> bool {
        let Some((robber, _)) = self.last else { return false };
        let me = robber.body;
        let far = me.s + SPIKES_AHEAD * if me.vs < 0.0 { -1.0 } else { 1.0 };
        let sane = self.chase.can_spike && self.chase.in_sight && self.chase.ending.is_none()
            && tick >= GO_TICK + SPIKES_AT
            && me.vs.abs() > 15.0
            && (ENDS.0 + 60.0..ENDS.1 - 100.0).contains(&far);
        if sane {
            self.chase.can_spike = false;
            self.chase.spikes = Some(Spikes { s: far, side: me.x.sign(), since: tick, used: false });
        }
        sane
    }

    fn end(&mut self, how: Ending, robber: Option<&Body>, police: &[Someone]) {
        self.chase.ending = Some(how);
        let bags = u32::from(self.chase.bags);
        self.points[ROBBER] += match how {
            Ending::Away => VAN + bags * BAG_AWAY,
            Ending::Outlasted => bags * BAG_KEPT,
            Ending::Busted | Ending::Gone => 0,
        } as f32;
        if how == Ending::Busted {
            for p in police {
                let near = robber.is_some_and(|r| apart(&p.body, r) < CLOSE);
                self.points[p.slot as usize % PLAYERS] += if near { BUST } else { HELPED } as f32;
            }
        }
        self.paid = Some(self.points.map(|p| p as u32));
    }
}

impl World {
    /// Picks the road and makes this one round of a chase on it, before play starts. The places on the grid come after
    /// it. `robber` is a player's number.
    pub fn with_chase_on(mut self, road: Road, robber: u8) -> Self {
        if road != Road::CutUp {
            return self.with_road(road).with_chase(robber);
        }
        // Here it has two ends like any other, and no run on it begins.
        self.road = road;
        self.traffic.all_one_way();
        self.with_chase(robber)
    }

    pub(crate) fn with_chase(mut self, robber: u8) -> Self {
        self.chase = Some(Chase { robber, ..Chase::default() });
        // With room for the robber too.
        self.loose.clear();
        self.slots.fill(0);
        self.hold_traffic(GRID + LEAD + 30.0, GRID - ROW - 14.0);
        self
    }

    pub fn is_robber(&self) -> bool {
        self.chase.is_some() && self.me as usize == ROBBER
    }

    /// Takes in what the referee says.
    pub fn hear_of_chase(&mut self, news: Chase) {
        let Some(old) = self.chase else { return };
        self.chase = Some(Chase { way: old.way, ..news });
        // Their own game usually notices first, but they may only just have missed them there.
        let fresh = |c: &Chase| c.spikes.is_some_and(|s| s.used);
        if fresh(&news) && !fresh(&old) {
            self.go_flat(&mut Vec::new());
        }
    }

    /// The front tires are gone.
    fn go_flat(&mut self, events: &mut Vec<Event>) {
        if !self.is_robber() || self.foot.is_some() {
            return;
        }
        for part in [Part::FrontLeft, Part::FrontRight] {
            if self.car.damage.step(part) < 2 {
                self.car.damage.set(part, damage::BROKEN);
                events.push(Event::Broke(part));
            }
        }
        if self.car.kind.is_bike() {
            self.car.damage = self.car.damage.on_two_wheels();
        }
    }

    /// The robber's own car against the spikes, and everybody's against the ends of the road.
    pub(crate) fn mind_chase(&mut self, before: f32, events: &mut Vec<Event>) {
        let Some(chase) = &mut self.chase else { return };
        let to = (self.car.x, self.car.s);
        if self.foot.is_none() && self.me as usize == ROBBER
            && let Some(spikes) = &mut chase.spikes
            && spikes.gets(before, to)
        {
            spikes.used = true;
            self.go_flat(events);
        }
        let end = if self.car.s > 0.0 { ENDS.1 } else { ENDS.0 };
        let way = end.sign();
        if let Some(w) = &mut self.foot {
            w.s = w.s.clamp(ENDS.0 + 0.5, ENDS.1 - 0.5);
            return;
        }
        let nose = self.car.kind.spec().half_length;
        if (self.car.s - end) * way <= -nose {
            return;
        }
        // Rows of old tires, which give a good deal.
        let mut body = self.car.body();
        body.s = end - nose * way;
        let lost = (body.vs * way).max(0.0) * 1.2;
        body.vs -= lost * way;
        self.car.take(&body);
        if lost > 1.5 {
            self.drop_drift();
            self.wear(Blow::on(&body, lost * 0.5, (body.x, end), (0.0, -way)), events);
            events.push(Event::Bump(lost));
        }
    }
}
