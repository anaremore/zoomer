//! Cut Up: a highway that never ends, with everybody on it going the same way.
//!
//! The road has one shape of `LAP` meters that comes again and again. Whoever is at the end
//! of it is put back to its start, together with everything around them, so that places on
//! the road stay small and exact however long a run lasts. `Run::laps` counts how often.
//!
//! Traffic is an endless stream in each lane. What the n-th vehicle of a lane is, where it
//! starts and how fast it goes follows from the seed and nothing else. The further along the
//! stream, the closer together they are and the faster, and nobody ever comes up to the one
//! ahead. Only those near the player are there at all, in a fixed number of places.
//!
//! In a match everybody has places of their own for the same stream, as they may be far apart.
//! So what they tell each other counts from the very start of the road, see `World::base`, and
//! vehicles go by their number in the stream, see `World::tag`.

use std::sync::Arc;

use crate::{exact::Exact, *};

/// The road repeats after this.
pub const LAP: f32 = 4000.0;
/// Further back than this it is the end of the lap before.
const BEFORE: f32 = -200.0;
/// How fast a run starts. The first cars are right there.
pub const START_SPEED: f32 = 50.0;
/// Points are paid out of this many parts of a combo each: see `Run::times`.
pub const STEP: u32 = 4;
/// The most that a combo multiplies points by.
pub const MOST_TIMES: u32 = 10;

/// Places for vehicles in one lane.
const PLACES: usize = 40;
/// Whoever is this far behind makes room for somebody ahead. They come back from where
/// nobody sees them do it, if the player lets the traffic go by.
const BEHIND: f32 = 260.0;
const BACK_AGAIN: f32 = 220.0;
/// Distances between vehicles in a lane (m): at the start, and far down the stream.
const GAPS: (f64, f64) = (74.0, 35.0);
/// How far down the stream half of that has happened, in vehicles.
const HALFWAY: f64 = 70.0;
/// How much faster traffic gets (m/s).
const FASTER: f64 = 8.0;
/// From the left: that is where people are in a hurry.
const SPEEDS: [f32; LANES] = [34.0, 32.0, 30.0, 28.0, 26.0, 24.0];
/// Free road at the start.
const CLEAR: f64 = 110.0;
/// In a match everybody rolls up side by side, and play begins here. They come from the start of the road.
const RUN_UP: f32 = START_SPEED * (GO_TICK / TICK_RATE) as f32;
/// How far each of them is behind the one before, so that four don't fill the road.
const STAGGER: f32 = 7.0;
/// Whoever goes again in a match starts this far behind a friend who is still driving.
const REJOIN: f32 = 45.0;
/// The own cars of the players have these numbers in a match.
const OWN: u16 = 0xff00;

/// Passing closer than this on both sides, this soon after each other, is threading.
const THREAD: (f32, f32) = (2.3, 0.4);
/// Passing somebody in the next lane this much faster pays a little too.
const FAST: f32 = 30.0;
/// So many touches, of cars or walls, and the points of a run start over at nothing.
pub const TOUCHES: u8 = 3;
/// Slower than this, a combo runs out three times as fast, and driving pays nothing.
const SLOW: f32 = 34.0;
/// Seconds until the next step of a combo goes, once it has run out.
const FADES: f32 = 0.7;
/// Losing this share of what wrecks the car elsewhere is the end here.
const FRAIL: f32 = 0.45;

/// How a run is going.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Run {
    /// How often the road has started over.
    pub laps: u32,
    /// How many runs there were before this one, in a match.
    pub number: u8,
    /// Where it began, in meters from the very start of the road.
    from: f64,
    pub threads: u32,
    pub overtakes: u32,
    /// The longest combo.
    pub best_combo: u32,
    /// How often something was touched since the points last started at nothing.
    pub touches: u8,
    /// The most points there were when that happened. A run is worth its best stretch.
    kept: u32,
    /// Meters driven that have not been paid for yet.
    rolled: f32,
    /// The last time that somebody was passed closely on the left and on the right.
    sides: [f32; 2],
    /// For trying things out: a crash costs time, and the run goes on. Never recorded.
    pub practice: bool,
}

impl Run {
    /// What points are multiplied by.
    pub fn times(combo: u32) -> u32 {
        (1 + combo / STEP).min(MOST_TIMES)
    }
}

/// Which part of the endless traffic is on the road right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stream {
    seed: u64,
    /// For each lane, the number of the vehicle furthest back.
    first: [i64; LANES],
    laps: i64,
    /// In a match, the steps until play begins. Until then traffic is still on its way to where it
    /// is at the start, and nobody comes from behind the players.
    delay: u32,
}

/// Where the player in this place on the grid is at a step before play begins, in a match.
pub fn rolls_up(slot: usize, tick: u32) -> (f32, f32) {
    let s = START_SPEED * tick as f32 / TICK_RATE as f32 - slot as f32 * STAGGER;
    (lane_x([2, 3, 1, 4][slot % PLAYERS]), s)
}

/// The n-th vehicle of a lane, with its start counted from the very beginning of the road.
fn vehicle(seed: u64, lane: usize, n: i64) -> Vehicle {
    let mut rng = Rng(seed ^ ((lane as u64 + 1) << 56) ^ (n as u64).wrapping_mul(0xd6e8_feb8_6659_fd93));
    let roll = rng.next();
    // Trucks keep to the right.
    let trucks = if lane < 2 { 0.02 } else if lane < 4 { 0.10 } else { 0.22 };
    let kind = if roll < trucks {
        Kind::Truck
    } else if roll < trucks + 0.2 {
        Kind::Van
    } else {
        Kind::Car
    };
    let along = n.max(0) as f64;
    let share = along / (HALFWAY + along);
    // Steps of a whole number of units each, as the exact sum is what keeps them apart.
    let ahead = GAPS.1 * n as f64 + (GAPS.0 - GAPS.1) * if n < 0 { n as f64 } else { HALFWAY * share };
    let gap = GAPS.1 + (GAPS.0 - GAPS.1) * (1.0 - share) * (1.0 - share);
    let room = (gap - 2.0 * f64::from(Kind::Truck.size().2) - 7.0).max(0.0);
    let start = ahead + f64::from(rng.next()) * room + if n < 0 { -20.0 } else { CLEAR + lane as f64 * 9.0 };
    Vehicle {
        kind,
        x: lane_x(lane),
        speed: SPEEDS[lane] + (FASTER * share) as f32,
        color: (rng.next() * 1000.0) as u32,
        start: (start * UNITS as f64) as i64,
    }
}

impl Stream {
    fn new(seed: u64) -> Self {
        Self { seed, first: [-2; LANES], laps: 0, delay: 0 }
    }

    /// The vehicle with this number, as seen from the start of this lap.
    fn get(&self, lane: usize, n: i64) -> Vehicle {
        let mut v = vehicle(self.seed, lane, n);
        v.start -= self.laps * LAP as i64 * UNITS;
        if self.delay > 0 {
            v.start += RUN_UP as i64 * UNITS;
        }
        v
    }

    /// The first there is of each lane.
    fn least(&self) -> i64 {
        if self.delay > 0 { 0 } else { i64::MIN }
    }

    /// The number of the vehicle in this place.
    fn number(&self, lane: usize, place: usize) -> i64 {
        let first = self.first[lane];
        first + (place as i64 - first).rem_euclid(PLACES as i64)
    }

    fn place(lane: usize, n: i64) -> usize {
        lane * PLACES + n.rem_euclid(PLACES as i64) as usize
    }

    /// Whole steps, as seconds lose their last digits in a long run.
    fn units(&self, time: f32) -> f64 {
        ((f64::from(time) * f64::from(TICK_RATE)).round() - f64::from(self.delay)) * (UNITS / i64::from(TICK_RATE)) as f64
    }

    pub(crate) fn position(&self, v: &Vehicle, time: f32) -> f32 {
        let moved = v.start + (f64::from(v.speed) * self.units(time)).round() as i64;
        (moved as f64 / UNITS as f64) as f32
    }

    /// The `start` of a vehicle that is at `s` now.
    pub(crate) fn start_for(&self, speed: f32, s: f32, time: f32) -> i64 {
        (f64::from(s) * UNITS as f64).round() as i64 - (f64::from(speed) * self.units(time)).round() as i64
    }
}

impl World {
    /// Whether this is an endless run.
    pub fn is_cut_up(&self) -> bool {
        self.cut.is_some()
    }

    /// What a run is worth: its best stretch between two times that the points started over.
    pub fn points(&self) -> u32 {
        self.stretch().max(self.cut.map_or(0, |run| run.kept))
    }

    /// The points since they last started at nothing.
    pub fn stretch(&self) -> u32 {
        (self.style as u32).min((1 << 24) - 1)
    }

    /// The car touched something and goes on. Leaning on the same thing for a while is one touch.
    pub(crate) fn touch(&mut self, events: &mut Vec<Event>) {
        let points = self.points();
        let Some(run) = &mut self.cut else { return };
        run.touches += 1;
        let left = TOUCHES - run.touches;
        if left == 0 {
            (run.touches, run.kept) = (0, points);
            self.style = 0.0;
        }
        events.push(Event::Touched(left));
    }

    /// How far the car has come since the start of the run, in meters.
    pub fn driven_so_far(&self) -> f64 {
        self.cut.map_or(0.0, |run| f64::from(run.laps) * f64::from(LAP)) + f64::from(self.car.s)
    }

    /// The same since this run began, which in a match may be anywhere.
    pub fn driven_in_run(&self) -> f64 {
        (self.driven_so_far() - self.cut.map_or(0.0, |run| run.from)).max(0.0)
    }

    /// Meters from the very start of the road to the start of this lap.
    pub fn base(&self) -> i32 {
        self.cut.map_or(0, |run| run.laps as i32 * LAP as i32)
    }

    /// What a vehicle is called in a match. Where everybody has the same places, that is its place.
    pub fn tag(&self, index: usize) -> u16 {
        let Some(stream) = &self.traffic.stream else { return index as u16 };
        if index >= LANES * PLACES {
            return OWN + (index - LANES * PLACES) as u16;
        }
        let (lane, place) = (index / PLACES, index % PLACES);
        (lane as i64 + stream.number(lane, place) * LANES as i64) as u16
    }

    /// The place of a vehicle by its tag, if it has one here at the moment.
    pub fn tagged(&self, tag: u16) -> Option<usize> {
        let Some(stream) = &self.traffic.stream else {
            return Some(usize::from(tag)).filter(|&i| i < self.traffic.vehicles.len());
        };
        if tag >= OWN {
            return Some(LANES * PLACES + usize::from(tag - OWN)).filter(|&i| i < self.traffic.vehicles.len());
        }
        let (lane, n) = (usize::from(tag) % LANES, i64::from(tag) / LANES as i64);
        (stream.first[lane]..stream.first[lane] + PLACES as i64).contains(&n).then(|| Stream::place(lane, n))
    }

    /// The `start` that this vehicle has if nobody ever touched it.
    pub fn first_start(&self, index: usize) -> Option<i64> {
        let stream = self.traffic.stream.as_ref().filter(|_| index < LANES * PLACES)?;
        let lane = index / PLACES;
        Some(stream.get(lane, stream.number(lane, index % PLACES)).start)
    }

    /// Everybody in a match sets off together, at the step at which all matches begin.
    pub(crate) fn start_together(&mut self) {
        let Some(stream) = &mut self.traffic.stream else { return };
        stream.delay = GO_TICK;
        if let Some(run) = &mut self.cut {
            run.from = f64::from(RUN_UP);
        }
        self.show_intro();
        self.roll_up();
        self.lay_traffic();
    }

    /// Side by side at the same speed, wherever the wheel is, until play begins.
    pub(crate) fn roll_up(&mut self) {
        let (x, s) = rolls_up(self.me.into(), self.tick);
        self.car = Car { x, s, speed: START_SPEED, gear: 3, ..Car::new(self.car.kind) };
    }

    /// Everything around us as it is by now if nobody has touched it.
    fn lay_traffic(&mut self) {
        let Some(mut stream) = self.traffic.stream else { return };
        let gone = |stream: &Stream, lane: usize, n: i64| stream.position(&stream.get(lane, n), self.time) < self.car.s - BEHIND;
        for lane in 0..LANES {
            // None overtakes another, so half of what is left can be ruled out each time.
            let (mut from, mut to) = (0, 1);
            while gone(&stream, lane, to) {
                (from, to) = (to, to * 2);
            }
            while from < to {
                let middle = (from + to) / 2;
                (from, to) = if gone(&stream, lane, middle) { (middle + 1, to) } else { (from, middle) };
            }
            stream.first[lane] = from;
        }
        self.traffic.stream = Some(stream);
        self.loose.clear();
        self.renumber();
        for lane in 0..LANES {
            for n in stream.first[lane]..stream.first[lane] + PLACES as i64 {
                self.replace(Stream::place(lane, n), stream.get(lane, n));
            }
        }
    }

    /// Another run in the same match, right away: behind a friend who is at `near`, as seen from here, or
    /// else where the last one ended.
    pub fn go_again(&mut self, near: Option<f32>) {
        let Some(run) = self.cut.filter(|_| self.phase == Phase::Done) else { return };
        let to = near.map_or(self.car.s, |s| s - REJOIN).max(-(self.base() as f32));
        self.cut = Some(Run { laps: run.laps, number: run.number.wrapping_add(1), sides: [f32::MIN; 2], practice: run.practice, ..Run::default() });
        self.go_to(to);
        self.car = Car { s: self.car.s, speed: START_SPEED, gear: 3, ..Car::new(self.car.kind) };
        let from = self.driven_so_far();
        self.cut.iter_mut().for_each(|run| run.from = from);
        let free = |a: &usize, b: &usize| self.room_ahead(*a, false).order(&self.room_ahead(*b, false));
        self.car.x = lane_x((0..LANES).max_by(free).unwrap_or(2));
        self.phase = Phase::Playing;
        (self.played, self.clock) = (0, 0.0);
        (self.crashed, self.invulnerable, self.touched) = (0.0, 2.0, 0.0);
        (self.style, self.boost) = (0.0, 0.5);
        (self.near_misses, self.cuts, self.crashes) = (0, 0, 0);
        // Nobody has seen anything of this run yet.
        self.tricks = None;
        self.end_combo();
        self.drop_drift();
        self.in_way.fill((f32::MAX, f32::MIN));
        self.refresh_ahead();
    }

    /// Goes along with a friend after a run is over, to watch them. They are at `near`, as seen from here.
    pub fn look_on(&mut self, near: f32) {
        if self.is_cut_up() && self.phase == Phase::Done {
            self.go_to(near.max(-(self.base() as f32)));
            // Nothing of the wreck comes along.
            (self.crashed, self.car.speed) = (0.0, 0.0);
        }
    }

    /// Puts the car at `s`, with the traffic that is there by now.
    fn go_to(&mut self, s: f32) {
        let far = (s - self.car.s).abs() > 100.0;
        self.car.s = s;
        while self.car.s >= LAP || self.car.s < BEFORE && self.cut.is_some_and(|run| run.laps > 0) {
            self.move_back(if self.car.s >= LAP { -LAP } else { LAP });
        }
        if far {
            self.lay_traffic();
        }
    }

    pub(crate) fn open_cut(&mut self) {
        self.mode = Mode::Race;
        self.harm = Harm::Off;
        // As random as the seed, and the same for everyone.
        let seed = self.traffic.vehicles.iter().fold(7, |h: u64, v| h.rotate_left(5) ^ v.start as u64);
        let stream = Stream::new(seed);
        let own = self.traffic.vehicles[self.traffic.vehicles.len() - PLAYERS..].to_vec();
        self.traffic.hole = false;
        let mut vehicles = vec![own[0]; LANES * PLACES];
        for lane in 0..LANES {
            for n in stream.first[lane]..stream.first[lane] + PLACES as i64 {
                vehicles[Stream::place(lane, n)] = stream.get(lane, n);
            }
        }
        vehicles.extend(own);
        self.traffic.vehicles = vehicles.into();
        self.traffic.stream = Some(stream);
        self.loose.clear();
        let all = self.traffic.vehicles.len();
        self.ride = self.own(self.me.into());
        self.slots = vec![0; all];
        self.taken = vec![false; all];
        self.woken = vec![0; all];
        self.stuck = vec![0; all];
        self.ahead = vec![false; all];
        self.in_way = vec![(f32::MAX, f32::MIN); all];
        // Rolling already, and off at the first step: nobody wants to wait for another try.
        self.go = 1;
        self.car = Car { x: lane_x(2), s: 0.0, speed: START_SPEED, gear: 3, ..Car::new(self.car.kind) };
        self.invulnerable = 0.0;
        self.ball.pos.s = -10_000.0;
        self.cut = Some(Run { sides: [f32::MIN; 2], ..Run::default() });
        self.refresh_ahead();
    }

    /// Puts everything back by a lap where the road starts over, and lets traffic from behind
    /// turn up ahead.
    pub(crate) fn flow(&mut self) {
        let Some(run) = &self.cut else { return };
        let by = if self.car.s >= LAP {
            -LAP
        } else if self.car.s < BEFORE && run.laps > 0 {
            LAP
        } else {
            0.0
        };
        if by != 0.0 {
            self.move_back(by);
        }
        if by != 0.0 || self.tick % 24 == 1 {
            self.recycle();
        }
    }

    /// Everything there is, by a lap.
    fn move_back(&mut self, by: f32) {
        let Some(run) = &mut self.cut else { return };
        run.laps = run.laps.saturating_add_signed(-(by / LAP) as i32);
        // All of these have digits to spare for this, so nothing is lost.
        self.car.s += by;
        for l in &mut self.loose {
            l.body.s += by;
        }
        for v in Arc::make_mut(&mut self.traffic.vehicles) {
            v.start += by as i64 * UNITS;
        }
        if let Some(stream) = &mut self.traffic.stream {
            stream.laps -= (by / LAP) as i64;
        }
        // The other players in a match.
        self.cars.iter_mut().for_each(|b| b.s += by);
        self.driven.iter_mut().for_each(|d| d.body.s += by);
        self.rivals.move_by(by);
    }

    fn recycle(&mut self) {
        let Some(mut stream) = self.traffic.stream else { return };
        let here = self.car.s;
        for lane in 0..LANES {
            // At most all of them, whatever happened.
            for _ in 0..PLACES {
                let first = stream.first[lane];
                let place = Stream::place(lane, first);
                let last = self.traffic.position(place, self.time);
                let body = self.loose_at(place).map_or(last, |l| l.body.s);
                if last.max(body) < here - BEHIND {
                    stream.first[lane] += 1;
                    self.replace(place, stream.get(lane, first + PLACES as i64));
                    continue;
                }
                if first <= stream.least() {
                    break;
                }
                let before = stream.get(lane, first - 1);
                if stream.position(&before, self.time) > here - BACK_AGAIN {
                    let place = Stream::place(lane, first - 1);
                    if self.vehicle(place).is_none_or(|b| b.s > here + 600.0) {
                        stream.first[lane] -= 1;
                        self.replace(place, before);
                        continue;
                    }
                }
                break;
            }
        }
        self.traffic.stream = Some(stream);
    }

    /// Somebody else takes this place in the traffic.
    fn replace(&mut self, place: usize, v: Vehicle) {
        *self.traffic.change(place) = v;
        if self.slots[place] > 0 {
            self.loose.remove(self.slots[place] as usize - 1);
            self.renumber();
        }
        (self.woken[place], self.stuck[place]) = (0, 0);
        if let Some(confirmed) = self.confirmed.get_mut(place) {
            *confirmed = false;
        }
        self.nudges.retain(|n| n.vehicle as usize != place);
        self.in_way[place] = (f32::MAX, f32::MIN);
        self.ahead[place] = self.traffic.position(place, self.time) > self.car.s;
        // Whoever was here is on none of these lists any more.
        let other = |i: &u32| *i as usize != place;
        self.near.retain(other);
        self.pairs.retain(|(a, b)| other(a) && other(b));
        self.paired.retain(other);
    }

    /// Runs out step by step instead of all at once, and sooner for whoever dawdles. Speed
    /// alone pays a little, so that the number moves from the first moment.
    pub(crate) fn keep_going(&mut self) {
        let Some(run) = &mut self.cut else { return };
        run.best_combo = run.best_combo.max(self.combo);
        if self.car.speed < SLOW {
            self.combo_left = (self.combo_left - 2.0 * DT).max(0.0);
        } else if self.crashed <= 0.0 {
            run.rolled += self.car.velocity_s().max(0.0) * DT;
            if run.rolled > 20.0 {
                // In whole points, or a long run would lose them in the rounding.
                run.rolled -= 20.0;
                self.style += 10.0;
            }
        }
        if self.combo_left <= 0.0 && self.combo > 0 {
            self.combo = (self.combo - 1) / STEP * STEP;
            self.combo_left = if self.combo > 0 { FADES } else { 0.0 };
        }
    }

    /// Passed somebody cleanly, on their left or right. Near misses are paid for elsewhere.
    pub(crate) fn passed(&mut self, right: bool, gap: f32, closing: f32, events: &mut Vec<Event>) {
        let Some(run) = &mut self.cut else { return };
        if gap > THREAD.0 {
            return;
        }
        let side = usize::from(right);
        run.sides[side] = self.time;
        let fast = (closing / 40.0).min(2.6);
        if self.time - run.sides[1 - side] < THREAD.1 {
            // The next one takes two others.
            run.sides = [f32::MIN; 2];
            run.threads += 1;
            self.combo += 1;
            self.combo_left = COMBO_SECONDS;
            let points = (120.0 * fast * self.streak()).round();
            self.boost = (self.boost + 0.06 * fast).min(1.0);
            events.push(Event::Threaded(points));
            self.earn(points, events);
        } else if gap >= NEAR_MISS_GAP && closing > FAST {
            run.overtakes += 1;
            if self.combo > 0 {
                self.combo_left = self.combo_left.max(COMBO_SECONDS * 0.6);
            }
            let points = (25.0 * fast.squared() * self.streak()).round();
            self.boost = (self.boost + 0.02 * fast).min(1.0);
            events.push(Event::Overtook(points));
            self.earn(points, events);
        }
    }

    /// Whether a hit that cost the car this much speed is one bad crash.
    pub(crate) fn wrecks(&self, lost: f32) -> bool {
        let limit = self.car.kind.spec().crash_speed;
        lost > if self.cut.is_some() { limit * FRAIL } else { limit }
    }

    /// What near misses and the like are multiplied by.
    pub(crate) fn streak(&self) -> f32 {
        match self.cut {
            Some(_) => Run::times(self.combo) as f32,
            None => 1.0 + 0.25 * (self.combo - 1).min(8) as f32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::tests::setup;

    fn start(seed: u64) -> World {
        setup(Road::CutUp, Mode::Race, 2, CarKind::Coupe, seed).world()
    }

    #[test]
    fn the_road_fits_its_own_start() {
        let road = Road::CutUp;
        let turn: f64 = (0..LAP as usize * 16).map(|i| f64::from(road.curvature(i as f32 / 16.0)) / 16.0).sum();
        assert!(turn.abs() < 1e-5, "{turn}");
        assert!((road.elevation(LAP - 0.01) - road.elevation(0.0)).abs() < 1e-3);
        assert_eq!(road.curvature(700.0), road.curvature(700.0 + LAP));
    }

    #[test]
    fn a_crash_shows_where_it_was_and_practice_goes_on_whole() {
        for practice in [false, true] {
            let mut w = start(4);
            w.cut.as_mut().unwrap().practice = practice;
            let (mut events, mut hurt) = (Vec::new(), false);
            while w.tick < 120 * TICK_RATE && !(hurt && w.car.damage.is_whole()) && (practice || !hurt) {
                w.step(Input { throttle: 1.0, ..Input::default() }, &mut events);
                hurt |= crate::Part::PANELS.iter().any(|p| w.car.damage.level(*p) > 0);
                assert!((0..crate::Part::Nose as usize).all(|i| w.car.damage.level(crate::Part::ALL[i]) == 0), "it still drives");
            }
            assert!(hurt && w.car.damage.is_whole() == practice, "practice: {practice}");
        }
    }

    /// Along a wall for a second is one touch, and the third one takes the points, but not what the run is worth.
    #[test]
    fn the_third_touch_starts_the_points_over() {
        let mut w = start(4);
        let (mut events, mut touches) = (Vec::new(), Vec::new());
        while w.phase != Phase::Playing {
            w.step(Input::default(), &mut events);
        }
        w.style = 5000.0;
        for _ in 0..3 {
            for tick in 0..3 * TICK_RATE {
                // Beside all the traffic, at first against the wall.
                let edge = w.road.wall(1.0, w.car.s).0 - w.car.kind.spec().half_width;
                w.car.x = edge + if tick < TICK_RATE { 0.1 } else { -0.3 };
                w.step(Input { throttle: 1.0, ..Input::default() }, &mut events);
            }
            touches.extend(events.drain(..).filter_map(|e| if let Event::Touched(left) = e { Some(left) } else { None }));
        }
        assert_eq!((touches, w.phase), (vec![2, 1, 0], Phase::Playing));
        assert!(w.points() >= 5000 && w.stretch() < 500, "{} {}", w.points(), w.stretch());
    }

    #[test]
    fn a_new_run_has_everybodys_interest() {
        let mut w = start(4).with_car(CarKind::Rocket);
        w.phase = Phase::Done;
        w.tricks = Some(crate::Tricks { on: None, interest: 0.2 });
        w.go_again(None);
        assert_eq!(w.phase, Phase::Playing);
        assert_eq!(w.tricks.unwrap_or_default().interest, 1.0);
    }

    /// Ten minutes of anybody's traffic: on the rails nobody ever touches the one ahead.
    #[test]
    fn traffic_never_runs_into_itself_and_gets_denser() {
        for lane in 0..LANES {
            for n in -5..900 {
                let (a, b) = (vehicle(3, lane, n), vehicle(3, lane, n + 1));
                assert!(b.speed >= a.speed);
                let gap = (b.start - a.start) as f64 / UNITS as f64;
                let long = f64::from(a.kind.size().2 + b.kind.size().2);
                assert!(gap > long + 4.0, "{lane} {n}: {gap}");
            }
        }
        let long = |n: i64| (vehicle(3, 2, n + 40).start - vehicle(3, 2, n).start) as f64 / UNITS as f64 / 40.0;
        assert!(long(0) > 55.0 && long(400) < 40.0, "{} {}", long(0), long(400));
    }

    /// Where the road starts over, nobody may notice: neither what is near nor the car.
    #[test]
    fn a_lap_changes_nothing_around_the_car() {
        let mut w = start(4);
        w.cut.as_mut().unwrap().practice = true;
        let (mut laps, mut most, mut events) = (0, 0, Vec::new());
        let mut wanted = Input::default();
        while laps < 3 && w.tick < 600 * TICK_RATE {
            let see = |w: &World| -> Vec<(f32, f32)> {
                (0..w.traffic.vehicles.len()).filter_map(|i| w.vehicle(i)).map(|b| (b.x, b.s - w.car.s)).filter(|b| b.1.abs() < 200.0).collect()
            };
            let (before, was) = (see(&w), w.driven_so_far());
            if w.tick % 8 == 0 {
                wanted = bot::drive(&w);
            }
            w.step(wanted, &mut events);
            assert!((w.driven_so_far() - was).abs() < 0.6, "jumped from {was} to {}", w.driven_so_far());
            if w.cut.unwrap().laps != laps {
                laps = w.cut.unwrap().laps;
                let after = see(&w);
                assert!(before.len() > 10 && before.len().abs_diff(after.len()) <= 2);
                let close = before.iter().filter(|a| after.iter().any(|b| (a.0 - b.0).abs() < 0.3 && (a.1 - b.1).abs() < 0.6)).count();
                assert!(close + 2 >= before.len(), "{close} of {}", before.len());
            }
            let ahead = (0..w.traffic.vehicles.len()).filter_map(|i| w.vehicle(i)).filter(|b| (0.0..900.0).contains(&(b.s - w.car.s))).count();
            assert!(ahead > 40, "only {ahead} ahead at {}", w.driven_so_far());
            most = most.max(w.loose.len());
        }
        println!("{laps} laps in {} s, {} points, at most {most} off the rails, {} crashes", w.clock, w.points(), w.crashes);
        assert_eq!(laps, 3);
    }

    /// How far and how long the bot gets, for setting how hard it is.
    #[test]
    fn runs_end_in_a_crash_and_can_be_replayed() {
        let seeds: Vec<u64> = (1..=12).collect();
        let runs = bot::in_parallel(&seeds, |&seed| {
            let setup = setup(Road::CutUp, Mode::Race, 2, CarKind::GARAGE[seed as usize % 6], seed);
            let (mut recorder, mut w) = (Recorder::new(setup), start(seed).with_car(setup.car));
            let (mut wanted, mut events) = (Input::default(), Vec::new());
            while w.phase != Phase::Done && w.tick < 400 * TICK_RATE {
                if w.tick % 8 == 0 {
                    wanted = bot::drive(&w);
                }
                w.step(recorder.take(wanted), &mut events);
            }
            let run = w.cut.unwrap();
            println!("{seed}: {:.0} s, {:.0} m, {} points, near {} cuts {} threads {} fast {}, combo {}", w.clock, w.driven_so_far(), w.points(), w.near_misses, w.cuts, run.threads, run.overtakes, run.best_combo);
            recorder.finish(&w)
        });
        let whole: Vec<_> = runs.into_iter().flatten().collect();
        assert!(!whole.is_empty());
        for r in whole {
            assert_eq!(r.check(), Ok(()));
            let copy = Recording::decode(&r.encode()).unwrap();
            assert_eq!(copy.replay(), Ok(r.claim));
        }
    }
}
