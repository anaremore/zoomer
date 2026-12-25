//! What one can show on two wheels: riding on the back one (a wheelie) or on the front one (an endo), and turning over
//! in the air. The button only lets the rider throw their weight about. The rest is up to gas and brake, as it is for
//! real: on the ground gas lifts the front and the brakes lift the back, and in the air gas turns the bike backwards
//! and the brakes turn it forwards. Whoever has a stick leans with it instead, as far as they like: back for the front
//! wheel and ahead for the back one, and the same way round in the air, where it needs no pedals.
//!
//! On one wheel a bike is a broom on a palm. Up to a point it falls back down, and beyond that over: `Stunt::tips`.
//! The best place is close to that, with next to no gas, and staying there is the trick.
//!
//! Points come only once both wheels are down again, and the crowd gets tired of it: see `Tricks::interest`.

use crate::{bike::Balance, exact::Exact, *};
use std::f32::consts::TAU;

/// What a bike does for whoever wants to show off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stunt {
    /// How hard full gas lifts the front and the brakes the back, and how hard its weight pulls them down again, rad/s^2.
    pub lifts: f32,
    pub digs: f32,
    pub falls: f32,
    /// Where it stays up by itself, on the back wheel and on the front one, in radians.
    pub tips: (f32, f32),
    /// How hard the rider can turn it over in the air, rad/s^2, and how fast at most, rad/s.
    pub turns: (f32, f32),
    /// How far from level it may come down, on the back wheel and on the front one, in radians.
    pub saves: (f32, f32),
    /// What it is worth to see it done on this one, of all things.
    pub show: f32,
}

/// Beyond these there is nothing to hold on to: over the back, and over the handlebars.
const TOO_FAR: (f32, f32) = (1.30, 1.05);
/// A wheel that comes down faster than this isn't set down but dropped, rad/s.
const DROPPED: f32 = 2.6;
/// Without anybody at the handlebars gas and brakes do only this share.
const LET_GO: f32 = 0.3;
/// How close to level the rider gets it level again without turning it on purpose, in radians.
const NEARLY: f32 = 0.9;
/// Nobody wants the nose further down or up than this to land, in radians.
const NOSE: (f32, f32) = (-0.2, 0.35);

pub(crate) fn too_far(pitch: f32) -> f32 {
    if pitch > 0.0 { TOO_FAR.0 } else { TOO_FAR.1 }
}

impl Help {
    /// How soon a bike is level in the air whose rider does nothing about it, 1/s.
    fn levels(self) -> f32 {
        [2.6, 4.5, 1.4][self as usize]
    }

    /// How much of a crooked landing the rider can save.
    fn saves(self) -> f32 {
        [1.0, 1.35, 0.8][self as usize]
    }
}

impl Stunt {
    /// One step on one wheel. `lifts` is whether the rider pulls at it, `leans` how far they lean back with the stick,
    /// and `pace` the share of its top speed.
    pub(crate) fn balance(&self, b: &mut Balance, (gas, digs): (f32, f32), (lifts, leans): (bool, f32), pace: f32, help: Help, dt: f32) {
        let way = if b.pitch != 0.0 { b.pitch.sign() } else if leans != 0.0 { leans.sign() } else if digs > gas { -1.0 } else { 1.0 };
        let (up, mut rate) = (b.pitch.abs(), b.pitching * way);
        let (with, against) = ((leans * way).max(0.0), (-leans * way).max(0.0));
        let hands = if lifts { 1.0 } else { LET_GO + (1.0 - LET_GO) * with };
        // At speed there is less left of the engine to do it with.
        let fades = (1.2 - 0.55 * pace).clamp(0.5, 1.0);
        let (tip, lift, sinks) = if way > 0.0 {
            (self.tips.0, self.lifts * gas * fades * hands, self.lifts * 0.8 * digs)
        } else {
            (self.tips.1, self.digs * digs * hands, self.falls * gas)
        };
        let sinks = sinks + self.falls * against;
        let weight = self.falls * (1.0 - up / tip);
        let mut turns = lift - sinks - weight;
        let slows = match help {
            Help::Sim => 1.0,
            Help::Normal => {
                // They lean into it when it gets too high, which is enough if the gas is off by then.
                turns -= self.falls * 1.2 * ((up - 0.85 * tip) / (0.6 * tip)).clamp(0.0, 1.0);
                2.0
            }
            Help::Relaxed => {
                // The gas only says how high, and never too high. Who leans says it with that as well.
                let much = if with > 0.0 { with } else { 1.0 };
                let to = if lift - sinks > 0.6 * self.falls { 0.85 * tip * (gas.max(digs)).min(1.0) * much } else { 0.0 };
                turns = ((to - up) * 14.0).clamp(-0.6 * self.falls, (lift - weight).max(0.0));
                4.0
            }
        };
        rate += (turns - rate * slows) * dt;
        let next = up + rate * dt;
        if next > 0.0 {
            (b.pitch, b.pitching) = (next * way, rate * way);
        } else {
            b.slam = (up > 0.0).then_some(-rate);
            (b.pitch, b.pitching) = (0.0, 0.0);
        }
    }
}

/// How far above the tires the middle of the weight of a bike is, around which it turns in the air.
pub fn turns_around(kind: CarKind) -> f32 {
    kind.spec().height * 0.36
}

impl Car {
    /// A bike of somebody else that is in the air, this high and tilted like that.
    pub fn flying(self, y: f32, lean: f32, pitch: f32) -> Self {
        let mut car = self.leaning(lean, pitch);
        car.fall.y = y;
        car.bike.iter_mut().for_each(|b| b.flying = true);
        car
    }

    /// Only for drawing it between two steps.
    pub fn balance_at(&mut self, lean: f32, pitch: f32) {
        self.bike.iter_mut().for_each(|b| (b.lean, b.pitch) = (lean, pitch));
    }

    /// How high the middle of its weight is above its tires, and how far the axles are from it.
    fn shape(&self) -> (f32, f32) {
        let spec = self.kind.spec();
        (turns_around(self.kind), spec.cycle.map_or(1.0, |c| c.base / 2.0))
    }

    /// How much higher the middle of a bike gets by standing on one wheel, in the step in which that leaves the ground too.
    pub(crate) fn lifted_off(&self, was: Option<Balance>) -> f32 {
        let (Some(now), was) = (self.bike.filter(|b| b.flying), was.unwrap_or_default()) else { return 0.0 };
        if was.flying || now.landed.is_some() {
            return 0.0;
        }
        let (high, half) = self.shape();
        let (sin, cos) = was.pitch.sine_cosine();
        half * sin.abs() - high * (1.0 - cos)
    }

    /// Whether a bike is so fast that the road drops away below it, on top of a hill.
    pub(crate) fn lifts_off(&self, road: Road) -> bool {
        let crest = road.crest(self.s);
        crest < 0.0 && road.tumbles() && self.kind.is_bike() && self.fall.y >= 0.0 && {
            let along = self.velocity_s();
            road.gravity(self.s) + crest * along * along < 0.0
        }
    }

    /// How far below its tires the lowest part of a bike in the air is, over ground that is this steep. Never above zero.
    pub(crate) fn hangs(&self, steep: f32) -> f32 {
        let Some(b) = self.bike.filter(|b| b.flying) else { return 0.0 };
        let (high, half) = self.shape();
        let (sin, cos) = (b.pitch - steep).sine_cosine();
        let wheels = -high * cos - half * sin.abs();
        // Upside down it is the head of whoever sits on it.
        let head = (self.kind.spec().height - high) * cos;
        (high + wheels.min(head)).min(0.0)
    }

    /// Seconds until it is down again, if the ground goes on as it does.
    fn aloft(&self, road: Road, b: &Body) -> f32 {
        let weight = (road.gravity(b.s) + road.crest(b.s) * b.vs * b.vs).max(2.0);
        let mut left = 0.0;
        for _ in 0..3 {
            let high = (self.fall.y - road.floor(b.x, b.s + b.vs * left)).max(0.0);
            left = (self.fall.rise + (self.fall.rise.squared() + 2.0 * weight * high).sqrt()) / weight;
        }
        left.max(0.0)
    }

    /// One step in the air for a bike that was balanced like this. Without the button the rider has the nose where the
    /// bike is going. With it they turn it over, and how far is their own business.
    pub(crate) fn soar(&mut self, was: Balance, input: &Input, road: Road, body: &Body, dt: f32) {
        let mut b = Self::glide(was, input.steer, dt);
        if !b.flying {
            (b.flying, b.stunt, b.thrown, b.turned) = (true, false, false, 0.0);
            b.pitch = wrap(b.pitch + b.steep);
        }
        let Some(cycle) = self.kind.spec().cycle else { return };
        let (hard, fast) = cycle.stunt.turns;
        let throws = if input.trick { input.throttle.clamp(0.0, 1.0) - input.brake.clamp(0.0, 1.0) } else { input.leans() };
        let throws = if throws.abs() < 0.05 { 0.0 } else { throws };
        let under = road.crest(body.s) * body.vs * body.yaw.cosine();
        let pace = self.speed.abs().max(8.0);
        let to = self.fall.rise.angle_over(pace).clamp(NOSE.0, NOSE.1);
        let off = wrap(to - b.pitch);
        let mut wanted = throws != 0.0;
        let quick = input.help.levels();
        let mut level = (off * quick - (b.pitching - under) * 2.0) * quick;
        if input.help == Help::Relaxed {
            // They only begin what they can finish, and then get it round in time.
            let left = self.aloft(road, body);
            let way = if b.pitching == 0.0 { throws.sign() } else { b.pitching.sign() };
            let goes = (off * way).wrapped(TAU);
            if off.abs() < NEARLY {
                wanted &= (TAU + off * throws.sign()) / fast + 0.2 < left;
            } else {
                wanted = false;
                let rate = (goes / (left - 0.15).max(0.05)).clamp(0.6 * fast, 1.4 * fast) * way;
                level = (rate - b.pitching) * 12.0;
            }
        } else if b.thrown && off.abs() > NEARLY {
            // Up there nothing stops it but making oneself long.
            level = -b.pitching * if input.help == Help::Sim { 0.3 } else { 0.8 };
        }
        if wanted {
            b.thrown = true;
            if b.pitching * throws.sign() < fast * throws.abs() {
                b.pitching += throws.sign() * hard * dt;
            }
        } else {
            b.pitching += level * dt;
        }
        b.turned += b.pitching * dt;
        let mut tilt = Tilt { roll: b.lean, pitch: b.pitch, rolling: 0.0, pitching: b.pitching };
        tilt.fly((0.0, under), dt);
        b.pitch = wrap(tilt.pitch);
        self.bike = Some(b);
    }

    /// It is on the ground, which is this steep there. What it is off by is how high the other wheel is.
    pub(crate) fn touch_down(&mut self, steep: f32, help: Help) {
        let (Some(b), Some(cycle)) = (&mut self.bike, self.kind.spec().cycle) else { return };
        b.steep = steep;
        if !std::mem::take(&mut b.flying) {
            return;
        }
        let off = wrap(b.pitch - steep);
        let (back, nose) = (cycle.stunt.saves.0 * help.saves(), cycle.stunt.saves.1 * help.saves());
        b.landed = Some(b.turned);
        if help == Help::Relaxed {
            b.pitch = off.clamp(-nose, back);
        } else {
            b.pitch = off;
            b.lost = off > back || off < -nose;
        }
        // The springs have most of it.
        b.pitching = -b.pitch * 4.0;
        b.stunt = b.pitch.abs() > 0.03;
        if !b.stunt {
            (b.pitch, b.pitching) = (0.0, 0.0);
        }
    }
}

// ------------------------------------------------------------------- Points

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Wheelie,
    Endo,
    Backflip,
    Frontflip,
}

/// What somebody is showing, and how much of it everybody has seen already.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tricks {
    /// On one wheel: on which, for how long, how high it got, and what it pays if it ends well.
    pub on: Option<(Move, f32, f32, f32)>,
    /// 1 at first, and its square is what it pays. It goes down with everything that pays, and comes back with time, so that nobody gets rich by one
    /// endless wheelie or a hundred short ones.
    pub interest: f32,
}

/// Lower than this, in radians, or slower than this, in m/s, a wheel in the air is no trick.
const SHOWN: f32 = 0.22;
const MOVING: f32 = 8.0;
/// And it takes this many seconds.
const LEAST: f32 = 0.8;
/// A second of it at 45 m/s for each radian, on the back wheel and on the front one, which is always slowing down.
const PAYS: (f32, f32) = (260.0, 460.0);
/// Going round once, backwards and forwards.
const FLIPS: (f32, f32) = (380.0, 440.0);
/// Seconds on one wheel after which two thirds of the interest are gone, and seconds until it is all back.
const TIRES: f32 = 5.0;
const RESTS: f32 = 40.0;
/// Going round once costs this share of it.
const SEEN: f32 = 0.35;
/// Less than this many points is too little for a streak.
const SOME: f32 = 80.0;
/// Short of a whole turn by this much still is one, in radians: ramps begin and end at an angle.
const NEARLY_ROUND: f32 = 0.9;

impl Default for Tricks {
    fn default() -> Self {
        Self { on: None, interest: 1.0 }
    }
}

impl World {
    /// After a step on a bike: what it adds, and what it pays once both wheels are down.
    pub(crate) fn score_tricks(&mut self, events: &mut Vec<Event>) {
        let Some(cycle) = self.car.kind.spec().cycle else {
            // Whoever changes to a car and back finds the crowd as it was.
            if let Some(t) = &mut self.tricks {
                (t.on, t.interest) = (None, (t.interest + DT / RESTS).min(1.0));
            }
            return;
        };
        let b = self.car.balance();
        if self.tricks.is_none() && !b.stunt && !b.flying && b.pitch == 0.0 {
            return;
        }
        let mut t = self.tricks.unwrap_or_default();
        let streak = 1.0 + 0.25 * self.combo.min(8) as f32;
        let spoiled = self.touched > 0.0 || b.lost || self.crashed > 0.0 || self.phase != Phase::Playing;
        let shows = !b.flying && b.pitch.abs() > SHOWN && self.car.speed > MOVING;
        t.interest = (t.interest + DT / RESTS).min(1.0);

        if let Some(turned) = b.landed.filter(|_| !spoiled) {
            let times = ((turned.abs() + NEARLY_ROUND) / TAU).floor();
            if times >= 1.0 {
                let (what, each) = if turned > 0.0 { (Move::Backflip, FLIPS.0) } else { (Move::Frontflip, FLIPS.1) };
                // Twice in one jump is worth more than two jumps.
                let points = each * times * (0.7 + 0.3 * times) * cycle.stunt.show * streak * t.interest.squared();
                t.interest *= (1.0 - SEEN * times).max(0.1);
                self.boost = (self.boost + 0.15 * times).min(1.0);
                self.showed(what, times, points, events);
            }
        }
        if spoiled || b.flying {
            // Off a ramp on one wheel it is over, and begins again behind it.
            t.on = None;
        } else if shows {
            let (what, pays) = if b.pitch > 0.0 { (Move::Wheelie, PAYS.0) } else { (Move::Endo, PAYS.1) };
            let before = t.on.filter(|on| on.0 == what).unwrap_or((what, 0.0, 0.0, 0.0));
            // Straight up is no better than where it balances.
            let high = b.pitch.abs().min(0.9);
            let points = pays * high * (self.car.speed / 45.0) * cycle.stunt.show * streak * t.interest.squared() * DT;
            t.on = Some((what, before.1 + DT, before.2.max(high), before.3 + points));
            t.interest -= t.interest * DT / TIRES;
            self.boost = (self.boost + 0.06 * t.interest * DT).min(1.0);
        } else if b.pitch == 0.0 && let Some((what, seconds, _, points)) = t.on.take() {
            let clean = b.slam.is_none_or(|s| s < DROPPED) && b.slide < 0.3;
            if clean && seconds > LEAST {
                self.showed(what, seconds, points, events);
            }
        }
        self.tricks = Some(t);
    }

    fn showed(&mut self, what: Move, much: f32, points: f32, events: &mut Vec<Event>) {
        // What everybody has seen enough of keeps no streak going.
        if points > SOME {
            self.combo += 1;
            self.combo_left = COMBO_SECONDS;
        }
        events.push(Event::Trick(what, much, points));
        self.earn(points, events);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BIKES: [CarKind; 4] = [CarKind::Scooter, CarKind::Cruiser, CarKind::Rocket, CarKind::DirtBike];

    fn riding(kind: CarKind, road: Road, s: f32, speed: f32) -> World {
        let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(road).with_car(kind);
        w.phase = Phase::Playing;
        (w.car.x, w.car.s, w.car.speed, w.car.fall.y) = (0.0, s, speed, road.floor(0.0, s));
        w
    }

    /// Does this for so many seconds, always at the same place if `stays`. What it paid, and whether they fell.
    fn does(w: &mut World, input: Input, seconds: f32, stays: bool) -> (f32, bool) {
        let mut events = Vec::new();
        for _ in 0..(seconds / DT) as usize {
            w.step(input, &mut events);
            if stays {
                (w.car.x, w.car.s, w.car.yaw) = (0.0, 500.0, 0.0);
            }
        }
        let paid = events.iter().map(|e| if let Event::Trick(.., points) = e { *points } else { 0.0 }).sum();
        (paid, events.iter().any(|e| matches!(e, Event::Thrown(_))))
    }

    #[test]
    fn relaxed_never_goes_over_and_sim_does() {
        for kind in BIKES {
            for back in [true, false] {
                let input = Input { trick: true, throttle: f32::from(back), brake: f32::from(!back), ..Input::default() };
                for (help, falls) in [(Help::Relaxed, false), (Help::Normal, true), (Help::Sim, true)] {
                    let mut w = riding(kind, Road::LongDrive, 500.0, 25.0);
                    assert_eq!(does(&mut w, Input { help, ..input }, 4.0, true).1, falls, "{kind:?} {help:?} {back}");
                }
            }
        }
    }

    /// Whoever turns over in the air with one kind of help lands with it, whatever they choose on the way down.
    #[test]
    fn another_choice_of_help_counts_once_the_bike_stands() {
        for then in [Help::Sim, Help::Relaxed] {
            let mut w = riding(CarKind::DirtBike, Road::MovieStudio, 2224.0, 42.0);
            w.played = TICK_RATE;
            let turns = Input { trick: true, throttle: 1.0, help: Help::Sim, ..Input::default() };
            does(&mut w, turns, 0.3, false);
            assert!(w.car.balance().flying);
            assert!(does(&mut w, Input { help: then, ..Input::default() }, 1.3, false).1, "{then:?}");
        }
        // The same goes for a walk around the bike, and then it does count.
        let mut w = riding(CarKind::DirtBike, Road::LongDrive, 500.0, 0.0);
        let sim = Input { help: Help::Sim, ..Input::default() };
        does(&mut w, sim, 1.5, false);
        does(&mut w, Input { door: true, ..sim }, DT, false);
        assert!(w.foot.is_some());
        does(&mut w, Input::default(), 1.0, false);
        assert_eq!(w.riding, Some(Help::Sim));
        (w.foot, w.car.speed) = (None, 25.0);
        does(&mut w, Input { help: Help::Relaxed, throttle: 1.0, ..Input::default() }, 0.5, false);
        assert_eq!(w.riding, Some(Help::Sim));
        w.car.speed = 0.0;
        does(&mut w, Input { help: Help::Relaxed, ..Input::default() }, 0.5, false);
        assert_eq!(w.riding, Some(Help::Relaxed));
        // And after a fall that puts them back on the road, though it rolls then.
        let mut w = riding(CarKind::DirtBike, Road::Downhill, 500.0, 25.0);
        w.played = TICK_RATE;
        does(&mut w, sim, DT, false);
        w.throw_off(crate::Blow::default(), &mut Vec::new());
        does(&mut w, Input::default(), 3.0, false);
        assert_eq!((w.riding, w.foot.is_none(), w.car.speed > 1.0), (Some(Help::Normal), true, true));
    }

    #[test]
    fn leaning_with_the_stick_lifts_either_wheel() {
        for kind in BIKES {
            for (lean, gas) in [(-1.0, 1.0), (1.0, 0.0)] {
                let mut w = riding(kind, Road::LongDrive, 500.0, 25.0);
                let input = Input { walk: (0.0, lean), throttle: gas, brake: 1.0 - gas, help: Help::Relaxed, ..Input::default() };
                assert!(!does(&mut w, input, 2.0, true).1);
                assert!(w.car.balance().pitch * -lean > SHOWN, "{kind:?} {lean}: {}", w.car.balance().pitch);
            }
        }
    }

    #[test]
    fn a_wheelie_pays_once_it_is_down_and_less_every_time() {
        let mut w = riding(CarKind::DirtBike, Road::LongDrive, 500.0, 25.0);
        let up = Input { trick: true, help: Help::Relaxed, throttle: 1.0, ..Input::default() };
        let down = Input { help: Help::Relaxed, ..Input::default() };
        let mut paid = Vec::new();
        for _ in 0..4 {
            assert_eq!(does(&mut w, up, 3.0, true).0, 0.0);
            paid.push(does(&mut w, down, 3.0, true).0);
            w.car.speed = 25.0;
        }
        assert!(paid[0] > 60.0 && paid.is_sorted_by(|a, b| a > b), "{paid:?}");
        assert!(paid[3] < paid[0] * 0.5, "{paid:?}");
        // A hop is no trick, and neither is it to stand there.
        let mut w = riding(CarKind::DirtBike, Road::LongDrive, 500.0, 25.0);
        assert_eq!(does(&mut w, up, 0.3, true).0 + does(&mut w, down, 1.5, true).0, 0.0);
        let mut w = riding(CarKind::DirtBike, Road::LongDrive, 500.0, 0.0);
        assert_eq!(does(&mut w, Input { brake: 0.5, throttle: 0.5, handbrake: true, ..up }, 5.0, true).0, 0.0);
    }

    #[test]
    fn a_flip_pays_if_it_is_all_the_way_round() {
        // Off the ramp by the ship.
        let jumps = |holds: f32, back: bool| {
            let mut w = riding(CarKind::DirtBike, Road::MovieStudio, 2224.0, 42.0);
            let turns = Input { trick: true, throttle: f32::from(back), brake: f32::from(!back), ..Input::default() };
            let (_, fell) = does(&mut w, turns, holds, false);
            let (paid, too) = does(&mut w, Input::default(), 1.6 - holds, false);
            (paid > 300.0, fell || too)
        };
        for back in [true, false] {
            assert_eq!(jumps(0.8, back), (true, false));
            // Not even halfway.
            assert_eq!(jumps(0.4, back), (false, true));
        }
        // The stick does it without the pedals.
        let mut w = riding(CarKind::DirtBike, Road::MovieStudio, 2224.0, 42.0);
        let (_, fell) = does(&mut w, Input { walk: (0.0, -1.0), ..Input::default() }, 0.8, false);
        let (paid, too) = does(&mut w, Input::default(), 0.8, false);
        assert!(paid > 300.0 && !fell && !too, "{paid}");
        // And too far.
        assert_eq!(jumps(1.5, true), (false, true));
    }
}
