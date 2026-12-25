//! How it plays Getaway, on both sides. The planner that finds its way through traffic does most of
//! the work: this decides which way to go, on which line and how fast.

use super::*;
use crate::chase::{Chase, ENDS, NEAR, VAN_X};

/// The robber turns round with this much road left.
const TURNS: f32 = 260.0;
/// Slow enough to go round without ending up in the wall, m/s.
const ROUND: f32 = 30.0;

/// Where to be, which way to face and how fast to go at most.
pub(super) struct Aim {
    pub way: f32,
    /// A line on the road, and what it costs to be a meter off it, in seconds.
    pub line: Option<(f32, f32)>,
    pub most: f32,
}

pub(super) fn decide(w: &World, chase: &Chase) -> Input {
    let robber = w.is_robber();
    let near = nearest(w);
    if let Some(me) = &w.foot {
        return if w.life == Life::Alive { on_foot(w, me) } else { Input::default() };
    }
    if w.crashed > 0.0 {
        return Input::default();
    }
    let broken = w.car.damage.broken();
    if w.disabled() || w.car.is_overturned() || robber && broken > 0 && near > 150.0 && chase.van.is_none_or(|s| (s - w.car.s).abs() > 200.0) {
        return Input { door: w.car.speed.abs() < 3.0, brake: f32::from(w.car.speed > 1.0), handbrake: true, ..Input::default() };
    }
    let aim = if robber { flee(w, chase) } else { hunt(w, chase) };
    let input = go(w, &aim);
    Input { lob: !robber && wants_spikes(w, chase), ..input }
}

/// How far away the nearest of the others is.
fn nearest(w: &World) -> f32 {
    let far = |b: Body| (b.x - w.car.x).long_side(b.s - w.car.s);
    w.seen_rivals().map(far).fold(f32::MAX, f32::min)
}

pub(super) fn facing(car: &Car) -> f32 {
    if car.heading().cosine() < 0.0 { -1.0 } else { 1.0 }
}

fn flee(w: &World, chase: &Chase) -> Aim {
    let car = &w.car;
    if let Some(van) = chase.van {
        let left = van - car.s;
        let far = left.abs();
        let way = if far < 6.0 { facing(car) } else { left.sign() };
        // The van stands on the right, with room in front and behind.
        let line = (far < 260.0).then_some((VAN_X - 2.4, 0.25));
        return Aim { way, line, most: (2.0 * 7.5 * (far - 5.0).max(0.0) + 64.0).sqrt() };
    }
    let way = if car.s > ENDS.1 - TURNS {
        -1.0
    } else if car.s < ENDS.0 + TURNS {
        1.0
    } else {
        facing(car)
    };
    Aim { way, line: None, most: f32::MAX }
}

fn hunt(w: &World, chase: &Chase) -> Aim {
    let car = &w.car;
    let seen = w.rival(chase.robber).filter(|_| chase.in_sight);
    let (x, s, vs) = seen.map_or((chase.place.0, chase.place.1, 0.0), |b| (b.x, b.s, b.vs));
    let (left, pace) = (s - car.s, vs.abs());
    let far = left.abs();
    if seen.is_none() {
        // Has a look round where they were seen last, and one of them minds the van.
        let post = if w.me == 1 { chase.van.unwrap_or(s) } else { s };
        let left = post - car.s;
        let way = if left.abs() < 25.0 { facing(car) } else { left.sign() };
        return Aim { way, line: None, most: if left.abs() < 80.0 { 22.0 } else { f32::MAX } };
    }
    if pace < 9.0 {
        // Pulls up right next to them.
        let way = if far < 14.0 { facing(car) } else { left.sign() };
        let beside = if (x - car.x).abs() < 0.5 { x } else { x + (car.x - x).sign() * 2.2 };
        let most = if far < NEAR * 0.6 { 0.0 } else { (2.0 * 8.0 * (far - NEAR * 0.5).max(0.0)).sqrt() };
        return Aim { way, line: (far < 90.0).then_some((beside, 0.12)), most };
    }
    let theirs = vs.sign();
    // Ahead of them they only have to wait for them to come, and to be in the way.
    let ahead = -left * theirs;
    if ahead > 0.0 {
        let meet = ahead / (pace + car.speed.max(0.0) * if facing(car) == theirs { -1.0 } else { 1.0 }).max(1.0);
        if ahead > 330.0 && meet > 5.0 {
            return Aim { way: -theirs, line: None, most: 45.0 };
        }
        let line = Some((x, if ahead < 120.0 { 0.10 } else { 0.03 }));
        let most = if ahead < 25.0 { pace * 0.72 } else if ahead < 90.0 { pace * 0.62 } else { pace * 0.5 };
        return Aim { way: theirs, line, most };
    }
    // Behind them: one goes for the bumper, the next for the lane beside, to get past.
    let passes = w.me % 2 == 0 && far < 40.0;
    let line = if passes { x + (car.x - x).sign() * 2.3 } else { x };
    let most = if passes { f32::MAX } else { pace + 9.0 + (far - 12.0).max(0.0) * 0.8 };
    Aim { way: theirs, line: (far < 70.0).then_some((line, 0.09)), most }
}

fn wants_spikes(w: &World, chase: &Chase) -> bool {
    // Not all of them at the same moment, and not always at the same one.
    let whim = w.traffic.vehicles.len() as u32 % 7;
    let ready = w.tick > GO_TICK + (22 + whim * 3 + u32::from(w.me) * 2) * TICK_RATE;
    let robber = w.rival(chase.robber);
    chase.can_spike && chase.in_sight && ready && robber.is_some_and(|b| b.vs.abs() > 35.0 && (b.s - w.car.s).abs() > 25.0)
}

/// Drives to where it wants to be.
pub(super) fn go(w: &World, aim: &Aim) -> Input {
    let car = &w.car;
    let spec = w.weather.on(car.kind.spec());
    let goal = if aim.way < 0.0 { PI } else { 0.0 };
    let turned = wrap(car.heading() - goal).abs();
    if aim.most < 1.0 {
        return Input { brake: f32::from(car.speed > 0.5), handbrake: car.speed < 6.0, ..Input::default() };
    }
    if turned > 0.7 && car.speed > ROUND {
        // Slows down straight ahead first.
        let on = facing(car);
        let bend = w.road.curvature(car.s + on * car.speed * 0.1) * on;
        let rate = sideways(car.kind, car.speed, car.velocity_x(), car.x, car.x) / car.speed;
        return Input { steer: car.steer_for(on * rate + bend * car.speed, w.weather), brake: 1.0, ..Input::default() };
    }
    let wall = w.road.wall(car.x, car.s);
    let at_wall = car.speed < 2.0
        && (car.heading() - wall.1 - goal).sine() * car.x.sign() * aim.way > 0.15
        && car.x.abs() + car.extent(&spec).0 > wall.0 - 0.5;
    let touching = car.speed < 2.0 && w.touched > 0.0;
    let jammed = car.speed < 3.0 && blocked(w, 1.0, if car.speed < 0.0 { 9.0 } else { 1.5 });
    if at_wall || touching || jammed || turned > 0.7 {
        return manoeuvre(w, Goal::Way(goal));
    }
    let (line, pedal) = plan(w, aim.way, false, aim.line);
    let rate = sideways(car.kind, car.speed.max(3.0), car.velocity_x(), car.x, line) / car.speed.max(3.0);
    let mut bend = w.road.curvature(car.s + aim.way * car.speed * 0.1) * aim.way;
    if car.x > HALF_ROAD {
        bend *= w.road.gain(car.x, car.s);
    }
    let steer = car.steer_for(aim.way * rate + bend * car.speed, w.weather);
    let mut most = aim.most;
    let share = if car.kind.is_bike() { 0.5 } else { 0.8 };
    for i in 0..16 {
        let ahead = i as f32 * 12.0;
        let bend = w.road.curvature(car.s + ahead * aim.way).abs();
        if bend > 0.0 {
            most = most.min((share * spec.grip / bend + 2.0 * 11.0 * ahead).sqrt());
        }
    }
    let gas = pedal == Pedal::Gas && car.speed < most;
    Input {
        steer,
        throttle: if gas { foot(car) } else if pedal == Pedal::Hold && car.speed < most { 0.4 } else { 0.0 },
        brake: if pedal == Pedal::Brake { 1.0 } else { ((car.speed - most) * 0.25).clamp(0.0, 1.0) },
        boost: gas && w.boost > 0.05 && car.speed + 4.0 < most,
        ..Input::default()
    }
}

/// Back into a car, any that goes. The robber would rather have one that nobody knows.
fn on_foot(w: &World, me: &Walker) -> Input {
    let fine = !w.disabled() && !(w.is_robber() && w.car.damage.broken() > 0);
    let good = |i: u32| i != w.ride || fine;
    if w.to_heave(me).is_some() {
        return Input { fix: true, ..Input::default() };
    }
    if me.act == Act::Free && w.at_hand().is_some_and(good) {
        return Input { door: true, ..Input::default() };
    }
    // What stands still counts as nearer. What comes this way will stop for somebody in its lane.
    let price = |i: u32| {
        let b = w.vehicle(i as usize).filter(|b| b.y > -LIP)?;
        let toward = (me.s - b.s) * b.vs > 0.0;
        let pace = b.vx.long_side(b.vs);
        let waits = pace < SLOW_ENOUGH;
        (good(i) && (waits || toward) && w.keeper(i).is_none_or(|k| k == w.me))
            .then_some((me.gap(&b) + if waits { 0.0 } else { 14.0 }, b, waits))
    };
    let best = w.near.iter().filter_map(|&i| price(i)).min_by(|a, b| a.0.order(&b.0));
    let Some((_, b, waits)) = best else {
        // Nobody about: out into the lanes, where somebody comes sooner or later.
        return Input { walk: ((lane_x(3) - me.x).clamp(-1.0, 1.0), 0.0), run: true, ..Input::default() };
    };
    let to = if waits {
        let (left, right) = (door(Kind::Car, &b, -1.0), door(Kind::Car, &b, 1.0));
        let far = |p: (f32, f32)| (p.0 - me.x).long_side(p.1 - me.s);
        if far(left) < far(right) && left.0.abs() < HALF_ROAD - 0.4 { left } else { right }
    } else {
        // Beside its lane is near enough for it to brake, and a little safer.
        (b.x, me.s)
    };
    let (x, s) = (to.0 - me.x, to.1 - me.s);
    let long = x.long_side(s).max(1.0);
    Input { walk: (x / long, s / long), run: long > 2.0, ..Input::default() }
}
