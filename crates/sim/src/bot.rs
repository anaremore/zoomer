//! A simple player, used to check that courses can be finished and to demo them.
//!
//! It imagines a few dozen ways to drive the next seconds, each a line across the
//! road and a way to use the pedals, and takes the one that should cost the least
//! time. It remembers nothing between calls.

mod hill;
mod pursuit;

use crate::*;
use std::f32::consts::PI;

/// How far ahead it plans, in steps of `TICK` seconds.
const STEPS: usize = 32;
const TICK: f32 = 0.125;
/// Meters of course a second is worth, strokes included.
const PACE: f32 = 23.0;
/// Seconds lost by driving past the ball and having to go back.
const OVERSHOT: f32 = 18.0;
/// Room to take behind the ball when backing up to it.
const RUN_UP: f32 = 50.0;
/// How far behind the ball to turn when going back for it the long way.
const TURN_AT: f32 = 55.0;
/// How much of what it dares on asphalt it dares on dirt, where nothing comes back as quickly.
const SURE: f32 = 0.9;
/// Of the grip on dirt, what it leans on with a bike: there is more room there than between cars.
const RIDES: f32 = 0.66;
/// So far before the short way of the dirt track it gets in line for it.
const FORKS: f32 = 75.0;
/// And so far before its end it moves over to the oval.
const COMES_OUT: f32 = 35.0;
/// Seconds until somebody who fell off a bike rides on.
const FALLEN: f32 = 10.0;
/// Seconds from a deadly crash to the start.
const REBORN: f32 = 6.0;

/// `TURN_AT` for a car. A bike comes round in less, and is quicker off again.
fn turn_at(kind: CarKind) -> f32 {
    if kind.is_bike() { 38.0 } else { TURN_AT }
}

/// Room to take behind the ball when backing up to it, and how fast that goes in the end (m/s).
/// Feet are slow, so a bike goes no further than it takes to hit a ball that is `aside` with a will.
fn backing_up(kind: CarKind, aside: f32) -> (f32, f32) {
    if kind.is_bike() { (aside.clamp(18.0, 24.0), 3.3) } else { (RUN_UP, 12.0) }
}

/// What a fall counts for. In the middle of the traffic there may be no safe way out, so whoever
/// stands there gets bolder now and then.
fn fallen(w: &World) -> f32 {
    if w.car.speed.abs() < 4.0 && w.tick / TICK_RATE % 7 > 3 { FALLEN * 0.2 } else { FALLEN }
}

/// Seconds that a rider loses who hits something at `pace` and has `lost` less of it afterwards.
/// `None` if that is not enough to come off.
fn fall(w: &World, pace: f32, lost: f32) -> Option<f32> {
    let clings = w.car.kind.spec().cycle?.clings;
    // Alone, whoever dies has all of the way before them again.
    let again = if w.role == Role::Guided { 20.0 } else { REBORN + (w.road.progress(w.car.s) - ROAD_START).max(0.0) / 28.0 };
    // It may turn out a little worse than it looks from here.
    let deadly = if pace > 38.0 { ((lost - 26.0) / 8.0).clamp(0.0, 1.0) } else { ((lost - 40.0) / 8.0).clamp(0.0, 1.0) };
    (lost > clings * 0.85).then_some(fallen(w) + (again - FALLEN).max(0.0) * deadly)
}

#[derive(Clone, Copy, PartialEq)]
enum Pedal {
    Gas,
    Hold,
    Brake,
    /// Stay behind the ball.
    Follow,
}

/// Another vehicle as the car's plan sees it: `s` counts the way the car is going.
struct Other {
    x: f32,
    s: f32,
    vx: f32,
    vs: f32,
    half_width: f32,
    half_length: f32,
    mass: f32,
    kind: Kind,
    /// Not a vehicle, but the hole.
    hole: bool,
    /// Another player's car, which the ball doesn't touch.
    rival: bool,
}

pub fn drive(w: &World) -> Input {
    drive_by(w, takes_short(w))
}

/// How likely it takes the way through the middle of the dirt track on a lap. Nearly always with the bike that is made for
/// that, and otherwise now and then, as others would.
pub fn likes_short(w: &World) -> f32 {
    match w.car.kind {
        _ if w.road != Road::DivotDowns => 0.0,
        CarKind::DirtBike => 0.85,
        _ => 0.12,
    }
}

/// The same choice on the same lap, whatever race it is.
fn takes_short(w: &World) -> bool {
    let lap = dirt::lap(w.car.s).0;
    Rng(u64::from(lap) << 16 | u64::from(w.me) << 8 | w.car.kind as u64).next() < likes_short(w)
}

/// The same with a way that somebody else has chosen for it.
pub fn drive_by(w: &World, short: bool) -> Input {
    let input = decide(w, short);
    // The further a bike leans, the less its brakes may do.
    let upright = (1.25 - w.car.balance().lean.abs() * 1.5).clamp(0.15, 1.0);
    // It knows when left is right.
    let steer = if w.twist == Some(Twist::Mirror) { -input.steer } else { input.steer };
    Input { brake: input.brake * upright, steer, ..input }
}

fn decide(w: &World, takes: bool) -> Input {
    if let Some(chase) = &w.chase {
        return pursuit::decide(w, chase);
    }
    if w.is_downhill() {
        return hill::decide(w);
    }
    if let Some(walker) = &w.foot {
        return match w.life {
            Life::Alive => walk(w, walker),
            // It has seen its crashes before.
            Life::Dying(_) => Input { jump: true, ..Input::default() },
            Life::Ghost { on: Some(_), .. } => Input::default(),
            // Rides along with whatever goes its way.
            Life::Ghost { .. } => Input {
                door: w.passing().and_then(|v| w.anywhere(v)).is_some_and(|b| b.vs > RUN),
                walk: ((lane_x(3) - walker.x).clamp(-1.0, 1.0), 1.0),
                run: true,
                ..Input::default()
            },
        };
    }
    if wants_out(w) {
        let stopped = w.car.speed.abs() < 1.0;
        return Input { door: stopped, brake: f32::from(w.car.speed > 1.0), handbrake: true, ..Input::default() };
    }
    let car = &w.car;
    let spec = car.spec_in(w.weather);
    let golf = w.mode == Mode::Golf;
    // How far past the ball it is.
    let past = car.s + spec.half_length - w.ball.pos.s;
    let turned = wrap(car.heading()).abs();

    // Down on the haul road, with the ball up on the ledge beside it.
    // A bike goes all the way back to where it gets up with ease.
    let step = if car.kind.is_bike() { 0.1 } else { 0.6 };
    let quarry = w.road == Road::QuarryDrop;
    let below = quarry && car.x > quarry::SIDE && car.fall.y < quarry::floor(quarry::SIDE - 0.1, car.s) - step;
    if golf && (past > 0.0 || below) && let Some(input) = climb_back(w) {
        return input;
    }

    // Going back for the ball on the other side of the road, unless it rolls this way.
    let back = golf && turned > PI - 0.5 && past > -turn_at(car.kind) && car.s > ROAD_START + 35.0;
    // The ball counts as missed until there is room for a good swing. Slow and off to
    // one side there is no getting in line any more.
    let aside = (w.ball.pos.x - car.x).abs() - spec.half_width;
    let run_up = if car.gear < 0 && !blocked(w, -1.0, 4.0) {
        backing_up(car.kind, aside).0
    } else if car.speed < 6.0 && w.ball.vel.s < 4.0 {
        // Well short of how far it backs up, or it would never make up its mind.
        if car.kind.is_bike() { aside.clamp(6.0, 12.0) } else { (aside * 1.5).clamp(8.0, 21.0) }
    } else if car.kind.is_bike() {
        if car.speed < 10.0 { aside.clamp(0.0, 12.0) } else { 0.0 }
    } else if car.speed < 10.0 {
        (aside * 1.5).clamp(0.0, 21.0)
    } else {
        0.0
    };
    // Rolling along beside or behind the car it only takes some braking.
    let rolling = w.ball.vel.s > 8.0 && past < 50.0 && turned < 0.5 && car.speed > 5.0;
    let missed = golf && past > -run_up && !rolling;
    let wall = w.road.wall(car.x, car.s);
    let at_wall = car.speed < 2.0
        && (car.heading() - wall.1).sine() * car.x.sign() > 0.15
        && car.x.abs() + car.extent(&spec).0 > wall.0 - 0.5;
    let touching = car.speed < 2.0 && w.touched > 0.0;
    let jammed = car.speed < 3.0 && blocked(w, 1.0, if car.speed < 0.0 { 9.0 } else { 1.5 });
    if !missed && !back && let Some(input) = nose_to_nose(w) {
        return input;
    }
    if (missed || at_wall || touching || jammed || turned > 0.7) && !(back && car.speed > 6.0) {
        return manoeuvre(w, if missed { Goal::Ball } else { Goal::Way(0.0) });
    }
    let way = if back { -1.0 } else { 1.0 };

    // On the oval the packed line is the quick one, and the short one too.
    let dirt = w.road.is_dirt();
    let oval = w.road == Road::DivotDowns;
    let short = oval && dirt::short(car.s).is_some();
    // Where there is no room beside the line it stays on that.
    let narrow = w.road.is_narrow(car.s);
    let on = |far: f32| if oval { dirt::onward(car.s, far, takes) } else { car.s + far * way };
    let aim = dirt.then(|| {
        let at = on(car.speed * 0.6);
        let (from, to) = w.road.packed(at);
        let line = (from + to) / 2.0;
        // From one of them to the other there is not much room.
        let turns_off = oval && !short && takes && dirt::short(on(FORKS)).is_some();
        // Coming back out of the middle, the barrier is close on the left, and closes in.
        let comes_out = !narrow && car.x < -HALF_ROAD + 3.0;
        // It is over there before that, but not so quickly that it slides into the turn.
        let line = if short && dirt::short(on(COMES_OUT)).is_none() { line + 2.5 } else if comes_out { line.min(car.x + 6.0) } else { line };
        if turns_off { (-dirt::ASIDE, 1.0) } else { (line, if comes_out { 1.0 } else if narrow { 0.3 } else { 0.05 }) }
    });
    let (line, pedal) = plan(w, way, golf && !back, aim);
    let rate = sideways(car.kind, car.speed.max(3.0), car.velocity_x(), car.x, line)
        / car.speed.max(3.0);
    let mut bend = w.road.curvature(on(car.speed * 0.1)) * way;
    if car.x > HALF_ROAD || w.quarry.is_some() || dirt {
        bend *= w.road.gain(car.x, car.s);
    }
    // A bank does its part for a bike.
    let bank = if dirt && car.kind.is_bike() { 9.81 * w.road.slope(car.x, car.s).0 / car.speed.max(7.0) } else { 0.0 };
    let steer = car.steer_for(way * rate + bend * car.speed + bank, w.weather);
    let steer = if car.kind.is_bike() { (steer + car.unbent(w.harm, w.weather)).clamp(-1.0, 1.0) } else { steer };

    let steer = if dirt && car.kind.is_bike() {
        // Leaning over any further than the ground holds would lay it down.
        let holds = spec.grip_on(w.road.ground(car.x, car.s));
        steer.clamp(-holds, holds)
    } else {
        steer
    };

    // Slow down in time for the bends ahead, and to 26 m/s for turning round.
    let mut most = if back {
        (26.0_f32.squared() + 12.0 * (past + turn_at(car.kind) - 30.0).max(0.0)).sqrt()
    } else {
        f32::MAX
    };
    // A bike can't slide wide of trouble, so it keeps something to lean further with.
    let share = if car.kind.is_bike() { 0.5 } else { 0.8 };
    let mut eases = 1.0_f32;
    for i in 0..16 {
        let ahead = i as f32 * 12.0;
        let bend = w.road.curvature(on(ahead)).abs();
        if bend > 0.0 && dirt {
            let holds = spec.grip * if spec.cycle.is_some() { spec.grip_on(Ground::Packed) } else { car.tires.grip_on(Ground::Packed) };
            // In the middle it stays on the line, which leads up on the bank.
            let there = on(ahead);
            let x = if w.road.is_narrow(there) { (w.road.packed(there).0 + w.road.packed(there).1) / 2.0 } else { car.x };
            let bend = bend * w.road.gain(x, there);
            let (share, holds) = match spec.cycle {
                // Off the line it slides sooner, and doesn't get back up.
                Some(_) => (RIDES, holds.min(spec.grip * spec.grip_on(w.road.ground(x, there)))),
                None => (share * SURE, holds),
            };
            // On the oval a bike gets over to its line late, and keeps some of what the bank gives for that.
            let bank = 9.81 * w.road.slope(x, there).0 * if spec.cycle.is_some() && !narrow { 0.5 } else { 1.0 };
            most = most.min(((share * holds + bank) / bend + 2.0 * 6.0 * ahead).sqrt());
            if i < 2 {
                // What the turn takes of the grip is missing for the gas.
                eases = eases.min((1.15 - car.speed.squared() * bend / holds).clamp(0.25, 1.0));
            }
        } else if bend > 0.0 {
            most = most.min((share * spec.grip / bend + 2.0 * 11.0 * ahead).sqrt());
        }
    }
    if let Some(cycle) = spec.cycle.as_ref().filter(|_| quarry && !back) {
        most = most.min(quarry::dares(car.x, car.s, cycle));
    }
    if w.road == Road::BunkerHill {
        most = most.min(motocross::dares(car.s));
    } else if short || takes {
        most = most.min(dirt::dares(on, &spec));
    }
    let pedal = if pedal == Pedal::Follow {
        let faster = follow_speed(&spec, &w.ball, car.s) - car.speed;
        if faster > 0.5 { Pedal::Gas } else if faster > -1.5 { Pedal::Hold } else { Pedal::Brake }
    } else {
        pedal
    };
    if dirt && car.tumble.is_some_and(|t| t.load <= 0.0) {
        // In the air both pedals only tip a car over.
        return Input { steer, ..Input::default() };
    }
    let gas = pedal == Pedal::Gas && car.speed < most;
    Input {
        steer,
        throttle: if gas { foot(car) * eases } else if pedal == Pedal::Hold { 0.4 } else { 0.0 },
        brake: if pedal == Pedal::Brake || car.speed > most + 1.0 { 1.0 } else { 0.0 },
        boost: gas && !back && w.boost > 0.05,
        ..Input::default()
    }
}

/// In the quarry: up the haul road to a ball that lies above a ledge, which nobody gets up from its front.
fn climb_back(w: &World) -> Option<Input> {
    let (car, ball) = (&w.car, &w.ball.pos);
    if w.road != Road::QuarryDrop {
        return None;
    }
    // A ball in the air may well come down here yet.
    let above = |j: &quarry::Jump| ball.s < j.lip + 1.0 && car.s > j.from - 15.0 && (car.s > j.lip || car.x > quarry::SIDE);
    if !quarry::is_down(&w.ball) || !quarry::JUMPS.iter().any(above) {
        return None;
    }
    let on_haul = car.x > quarry::SIDE + 1.5;
    // A truck stops right in front of a bike. That gets round it in little room, and has to.
    let up = if car.kind.is_bike() && car.speed < 10.0 { -5.0 } else { -30.0 };
    let (across, along) = if on_haul { (19.0 - car.x, up) } else { (19.0 - car.x, 6.0) };
    let off = wrap(across.angle_over(along) - car.heading());
    let slow = car.speed < 3.0;
    // Up against the barrier or the rock.
    let nose = car.x + car.heading().sine() * car.kind.spec().half_length;
    let front = car.s + car.heading().cosine() * (car.kind.spec().half_length + 0.8);
    let cliff = quarry::floor(nose, front) > car.fall.y + 0.6;
    let rock = car.kind.is_bike() && car.x > quarry::SIDE && nose < quarry::SIDE + 0.4
        && quarry::floor(quarry::SIDE - 0.1, front) > car.fall.y + 0.6;
    let stuck = cliff || rock || nose > quarry::EDGE - 0.8 || on_haul && nose < quarry::SIDE + 0.8;
    let caught = stuck || w.touched > 0.0 || blocked(w, 1.0, 2.0);
    // Back and forth, as a bus is nearly as long as the haul road is wide.
    let backs = if car.kind.is_bike() {
        // That needs a run-up on foot, and then comes round by itself.
        w.tick / TICK_RATE % 3 != 0 && (slow && caught || car.gear < 0 && car.speed < -0.5)
    } else {
        slow && caught && w.tick / TICK_RATE % 3 == 0 || !caught && car.gear < 0 && car.speed < -0.5 && off.abs() > 1.2
    };
    if backs {
        // Backs off a little, turning on the way.
        return Some(Input { brake: 0.6, steer: -off.sign(), ..Input::default() });
    }
    let most = if off.abs() > 0.4 { 7.0 } else { 24.0 };
    Some(Input {
        steer: (off * 2.0).clamp(-1.0, 1.0),
        throttle: if car.speed < most { 0.6 } else { 0.0 },
        brake: if car.speed > most + 2.0 { 0.8 } else { 0.0 },
        ..Input::default()
    })
}

/// How far down the gas goes: less while the back steps out or the wheels spin.
fn foot(car: &Car) -> f32 {
    (1.4 - car.drift.abs().min(0.3) * 2.0 - car.spun.abs() * 0.2).clamp(0.2, 1.0)
}

/// A move with the gas pressed only as far as it does any good.
fn eased(input: Input, car: &Car) -> Input {
    let throttle = if input.handbrake { input.throttle } else { input.throttle * foot(car) };
    Input { throttle, ..input }
}

/// Whether it pays to stop and repair the car. A single broken part only does early on,
/// once the car has come to a halt anyway, and nothing does just before the end.
fn wants_out(w: &World) -> bool {
    if w.crashed > 0.0 || w.phase != Phase::Playing {
        return false;
    }
    if w.car.is_overturned() {
        return true;
    }
    let broken = w.car.damage.broken();
    let left = COURSE_LENGTH - w.road.progress(w.car.s);
    let pays = broken > 1 && left > 600.0 || broken == 1 && left > 1800.0 && w.car.speed.abs() < 4.0;
    w.disabled() || pays && !boxed_in(w, &w.car.body())
}

/// Seconds that a car should lose by going over a place where one side of it is higher up than the other.
fn tips(road: Road, x: f32, s: f32, half_width: f32) -> f32 {
    let bank = (road.floor(x + half_width, s) - road.floor(x - half_width, s)).abs() / (2.0 * half_width);
    ((bank - 0.015) * 16.0).clamp(0.0, 4.0)
}

/// Whether somebody stands right up against a car, so that there may be no way round it.
fn boxed_in(w: &World, car: &Body) -> bool {
    w.loose.iter().any(|l| {
        let (b, room) = (&l.body, 1.0 + car.half_length);
        l.vehicle != w.ride
            && b.vs.abs() < 1.0
            && (b.x - car.x).abs() < b.half_width + room
            && (b.s - car.s).abs() < b.half_length + room
    })
}

/// Repairs the car and gets back in.
fn walk(w: &World, me: &Walker) -> Input {
    let Some(car) = w.vehicle(w.ride as usize) else { return Input::default() };
    if w.to_heave(me).is_some() {
        return Input { fix: true, ..Input::default() };
    }
    if w.is_overturned(w.ride) {
        // Back onto its wheels first.
        let (x, s) = (car.x - me.x, car.s - me.s);
        let long = x.long_side(s).max(1.0);
        return Input { walk: (x / long, s / long), run: long > 6.0, ..Input::default() };
    }
    // Looks don't matter to it. Falling off a bike happens too often to mend every dent.
    let damage = &w.car.damage;
    let bike = w.car.kind.is_bike();
    let rides_on = bike && damage.broken() == 0;
    if !rides_on && w.work_at_hand().is_some_and(|p| !p.is_panel()) {
        return Input { fix: true, ..Input::default() };
    }
    let far = |p: &Part| p.distance(&car, me);
    let work = Part::ALL.into_iter().filter(|p| !rides_on && !p.is_panel() && damage.step(*p) > 0);
    let next = work.min_by(|a, b| far(a).order(&far(b)));
    // A car that still drives need not wait for others to make room.
    let enough = next.is_none() || !w.disabled() && boxed_in(w, &car);
    if enough && w.at_hand() == Some(w.ride) {
        return Input { door: true, ..Input::default() };
    }
    let mut to = if bike { beside(w, &car, me) } else { next.map_or((car.x, car.s), |part| around(&car, me, part)) };
    if bike && let Some(b) = w.at_hand().filter(|&i| i != w.ride).and_then(|i| w.vehicle(i as usize)) {
        let (over, along) = (b.x - me.x, me.s - b.s);
        let end = b.half_length + 0.6;
        if (over > 0.0) == (to.0 > b.x) && (over > 0.0) != (me.x > to.0) && along.abs() < end {
            // Another vehicle stands between them. Round its nearer end, or the other one if that is no good.
            let front = (to.1 > b.s) != (w.tick / TICK_RATE % 20 > 13);
            to = (me.x, b.s + if front { end + 0.6 } else { -end - 0.6 });
        }
    }
    // Now and then it steps back from whoever stopped for it and is in the way.
    let waits = |i: usize| i != w.ride as usize && w.vehicle(i).is_some_and(|b| me.gap(&b) < 6.0 && b.vs.abs() < 1.0);
    if w.tick / TICK_RATE % 15 > 10 && w.loose.iter().any(|l| waits(l.vehicle as usize)) {
        to = (-car.x.sign() * 6.0, me.s);
    }
    let (x, s) = (to.0 - me.x, to.1 - me.s);
    let long = x.long_side(s).max(1.0);
    Input { walk: (x / long, s / long), run: long > 6.0, ..Input::default() }
}

/// Where to stand to get to every part of a bike: beside it, on the nearer side that is on the road and not in the
/// rock.
fn beside(w: &World, bike: &Body, me: &Walker) -> (f32, f32) {
    let (sin, cos) = bike.yaw.sine_cosine();
    let side = |r: f32| (bike.x + r * cos, bike.s - r * sin);
    let rock = |at: &(f32, f32)| w.road.hilly() && w.road.floor(at.0, at.1) > me.y + quarry::STEP;
    let right = if w.road == Road::QuarryDrop { quarry::EDGE } else { HALF_ROAD };
    let on_road = |at: &(f32, f32)| at.0 > 0.36 - HALF_ROAD && at.0 < right - 0.36 && !rock(at);
    let far = |at: &(f32, f32)| (at.0 - me.x).long_side(at.1 - me.s);
    let near = [side(0.9), side(-0.9)].into_iter().filter(on_road).min_by(|a, b| far(a).order(&far(b)));
    near.unwrap_or((bike.x, bike.s))
}

/// Where to walk to get to a part of a car: round it, the shorter way that no wall blocks,
/// until the part is within reach.
fn around(car: &Body, me: &Walker, part: Part) -> (f32, f32) {
    let (sin, cos) = car.yaw.sine_cosine();
    let on_road = |(r, f): (f32, f32)| (car.x + r * cos + f * sin, car.s - r * sin + f * cos);
    let (wide, long, axle) = (car.half_width + 0.55, car.half_length + 0.55, car.half_length * 0.7);
    // Places to stand, once round the car.
    let right = [(0.0, long), (wide, long), (wide, axle), (wide, 0.0), (wide, -axle), (wide, -long)];
    let spots: [(f32, f32); 12] = std::array::from_fn(|i| {
        let (r, f) = right[i % 6];
        if i < 6 { (r, f) } else { (-r, -f) }
    });
    let free = |i: usize| on_road(spots[i]).0.abs() < HALF_ROAD - 0.36;
    let useful = |i: usize| {
        let (x, s) = on_road(spots[i]);
        free(i) && part.distance(car, &Walker::at(x, s, 0.0)) < Part::reach(car) - 0.1
    };
    let (r, f) = me.from(car);
    // Nothing is in the way of what is on the same side of the car.
    let clear = |(a, b): (f32, f32)| {
        let past = |v: f32, w: f32, half: f32| v * w.sign() > half + 0.2 && w.abs() > half;
        past(r, a, car.half_width) || past(f, b, car.half_length)
    };
    let away = |i: usize| (spots[i].0 - r).long_side(spots[i].1 - f);
    let start = (0..12).filter(|&i| free(i) && clear(spots[i])).min_by(|&a, &b| away(a).order(&away(b)));
    let Some(start) = start else { return on_road(spots[0]) };
    let ways = [1, 11].into_iter().filter_map(|step| {
        let path: Vec<usize> = (0..12).map(|i| (start + i * step) % 12).take_while(|&i| free(i)).collect();
        let end = path.iter().position(|&i| useful(i))?;
        let far: f32 = path[..=end].windows(2).map(|p| {
            (spots[p[0]].0 - spots[p[1]].0).long_side(spots[p[0]].1 - spots[p[1]].1)
        }).sum();
        // Cuts the corners that it can.
        let next = path[..=end].iter().rev().find(|&&i| clear(spots[i])).copied().unwrap_or(start);
        Some((far, next))
    });
    let best = ways.min_by(|a, b| a.0.order(&b.0));
    on_road(spots[best.map_or(start, |b| b.1)])
}

/// Sideways acceleration that brings the car onto a line and settles it there. A bike has to
/// lean first, so there is no hurrying it.
fn sideways(kind: CarKind, speed: f32, vx: f32, x: f32, line: f32) -> f32 {
    if kind.is_bike() {
        let most = (speed * 0.4).min(7.0);
        return ((((line - x) * 0.75).clamp(-most, most) - vx) * 2.2).clamp(-8.0, 8.0);
    }
    let most = (speed * 0.4).min(8.0);
    let want = ((line - x) * 1.1).clamp(-most, most);
    ((want - vx) * 3.5).clamp(-7.0, 7.0)
}

/// Picks the line and the pedal that should cost the least time. `aim` is a line to stay near, and what
/// every meter off it costs.
fn plan(w: &World, way: f32, playing: bool, aim: Option<(f32, f32)>) -> (f32, Pedal) {
    let car = &w.car;
    let spec = car.kind.spec();
    let mut others: Vec<Other> = (0..w.traffic.vehicles.len())
        .filter(|&i| w.loose_at(i).is_some() || (w.traffic.position(i, w.time) - car.s).abs() < 380.0)
        .filter_map(|i| Some((w.vehicle(i)?, w.traffic.vehicles[i].kind)))
        .map(|(b, kind)| Other {
            kind,
            x: b.x,
            s: (b.s - car.s) * way,
            vx: b.vx,
            vs: b.vs * way,
            half_width: b.half_width + (b.half_length - b.half_width) * b.yaw.sine().abs(),
            half_length: b.half_length,
            mass: b.mass,
            hole: false,
            rival: false,
        })
        .filter(|o| o.s > -40.0 && o.s < 380.0)
        .collect();
    // The robber has to think of those who come the other way. The police don't mind touching anybody.
    let minds = match &w.chase {
        Some(_) if w.is_robber() => 200.0,
        Some(_) if aim.is_some() => 0.0,
        _ => 40.0,
    };
    others.extend(w.solid_rivals().filter(|b| (b.s - car.s).abs() < minds).map(|b| Other {
        kind: Kind::Car,
        x: b.x,
        s: (b.s - car.s) * way,
        vx: b.vx,
        vs: b.vs * way,
        half_width: b.half_width,
        half_length: b.half_length,
        mass: b.mass,
        hole: false,
        rival: true,
    }));
    if let Some(spikes) = w.chase.and_then(|c| c.spikes).filter(|s| w.is_robber() && !s.used) {
        others.push(Other {
            kind: Kind::Car,
            x: spikes.side * HALF_ROAD / 2.0,
            s: (spikes.s - car.s) * way,
            vx: 0.0,
            vs: 0.0,
            half_width: HALF_ROAD / 2.0,
            half_length: 1.0,
            mass: 100.0,
            hole: false,
            rival: true,
        });
    }
    if w.traffic.hole && car.body().fits_hole() {
        others.push(Other {
            kind: Kind::Car,
            x: 0.0,
            s: (COURSE_LENGTH - car.s) * way,
            vx: 0.0,
            vs: 0.0,
            half_width: HOLE_HALF_SIZE - spec.half_width,
            half_length: HOLE_HALF_SIZE - spec.half_length,
            mass: 100.0,
            hole: true,
            rival: false,
        });
    }
    if w.road == Road::MovieStudio {
        // Most give way, so they only cost some speed.
        others.extend(studio::in_way(car.s, car.speed, way, w.tick).map(|((x, s, half_width, half_length), solid)| Other {
            kind: Kind::Car,
            x,
            s: (s - car.s) * way,
            vx: 0.0,
            vs: 0.0,
            half_width,
            half_length,
            mass: spec.mass * if solid { 4.0 } else { 0.4 },
            hole: false,
            rival: true,
        }));
    } else if w.road == Road::FinalApproach {
        // These roll along, and give way as well.
        others.extend(airport::in_way(car.s, car.speed, way, w.beat(w.tick)).map(|((x, s, half_width, half_length), speed)| Other {
            kind: Kind::Car,
            x,
            s: (s - car.s) * way,
            vx: 0.0,
            vs: speed * way,
            half_width,
            half_length,
            mass: spec.mass * 0.4,
            hole: false,
            rival: true,
        }));
    }

    let mut balls = Vec::new();
    if playing {
        let mut ball = w.ball;
        for step in 0..=STEPS {
            balls.push(ball);
            for part in 0..3 {
                let now = (step * 3 + part) as f32 * TICK / 3.0;
                if ball.teed {
                    break;
                }
                for o in others.iter().filter(|o| !o.hole && !o.rival) {
                    let (x, s) = (o.x + o.vx * now, car.s + o.s + o.vs * now);
                    if (s - ball.pos.s).abs() < 10.0 {
                        ball.collide(x, s, o.vs, o.kind);
                    }
                }
                ball.step(w.road, TICK / 3.0);
            }
        }
    }

    let mut best = (f32::MAX, car.x, Pedal::Gas);
    let side = spec.half_width + 0.25;
    let hills = w.road == Road::QuarryDrop;
    let edge = w.road.keep_in(f32::MAX, if playing { w.ball.pos.s } else { car.s }, side);
    // A shot that is still to come always looks better than one that it can see to the end. So with the ball lying
    // there and nothing in the way, a bike doesn't get to put it off.
    let goes = car.kind.is_bike() && playing && car.speed < 6.0 && w.ball.vel.s.abs() < 1.0
        && !others.iter().any(|o| o.s < 80.0 && (o.x - car.x).abs() < 8.0);
    let dirt = w.road.is_dirt();
    let inner = if dirt { w.road.keep_in(-ROUGH - HALF_ROAD, car.s, side) } else { 0.0 };
    let mut consider = |line: f32, wait: f32| {
        let line = line.clamp(if dirt { inner } else { side - HALF_ROAD }, edge);
        for pedal in [Pedal::Gas, Pedal::Hold, Pedal::Brake, Pedal::Follow] {
            if pedal == Pedal::Follow && (!playing || wait > 0.0) || goes && pedal != Pedal::Gas {
                continue;
            }
            let off = aim.map_or(0.0, |(to, each)| (line - to).abs() * each);
            let cost = imagine(w, &others, &balls, way, line, pedal, wait) + off;
            if cost < best.0 {
                best = (cost, if wait > 0.0 { car.x } else { line }, pedal);
            }
        }
    };
    for i in -11..=11 {
        consider(i as f32 * 1.1, 0.0);
    }
    consider(car.x, 0.0);
    if let Some((to, _)) = aim.filter(|_| dirt) {
        consider(to, 0.0);
    }
    if hills {
        // The haul road, clear of the ledges.
        for x in [15.0, 16.3, 19.0, 21.7, 23.0] {
            consider(x, 0.0);
        }
    }
    if playing {
        let near = w.ball.pos.s - car.s;
        let meet = balls[((near / car.speed.max(10.0) / TICK) as usize).min(STEPS)].pos.x;
        for i in -3..=3 {
            consider(meet + i as f32 * 0.35, 0.0);
        }
        for i in 1..=6 {
            consider(meet, i as f32 * 0.5);
        }
    }
    (best.1, best.2)
}

/// Speed that keeps the car just behind the ball while it gets in line.
fn follow_speed(spec: &CarSpec, ball: &Ball, s: f32) -> f32 {
    let gap = ball.pos.s - s - spec.half_length - BALL_RADIUS;
    (ball.vel.s + (gap - 5.0) * 0.8).max(0.0)
}

/// Seconds a plan should cost.
#[allow(clippy::too_many_arguments)]
fn imagine(w: &World, others: &[Other], balls: &[Ball], way: f32, line: f32, pedal: Pedal, wait: f32) -> f32 {
    let car = &w.car;
    let spec = car.spec_in(w.weather);
    let (mut x, mut s, mut v, mut vx) = (car.x, 0.0, car.speed.max(1.0), car.velocity_x());
    let top = if w.boost > 0.1 { spec.boost_top_speed } else { spec.top_speed };
    let power = spec.push * spec.top_speed * if w.boost > 0.1 { 0.38 } else { 0.27 };
    let mut cost = (line - car.x).abs() * 0.004;
    if car.kind.is_bike() {
        cost += if way < 0.0 && w.ball.pos.s > car.s + spec.half_length {
            // Past the ball it gets in line with it already, as there may be little room for that afterwards.
            (line - w.ball.pos.x).abs() * 0.1
        } else {
            // Meeting somebody head-on is worse there than anywhere else.
            if w.road.is_dirt() { 0.0 } else { (TEE_X * 0.5 - line * way).max(0.0) * 0.3 }
        };
    }
    let mut now = 0.0;
    // The pull of the lean that it has. Another one takes a while.
    let mut leans = bike::Cycle::pull_of(car.balance().lean);
    let hills = w.quarry.is_some();
    let mut tipped = 0.0_f32;
    // Up to here it flies.
    let high = car.fall.y - w.road.floor(car.x, car.s);
    let mut lands = if hills && high > 0.3 { quarry::flight(car.fall.y, car.fall.rise, v, w.road.gravity(car.s)) } else { 0.0 };
    for step in 0..STEPS {
        let (line, pedal) = if wait == 0.0 { (line, pedal) } else if now < wait { (car.x, pedal) } else { (line, Pedal::Gas) };
        now += TICK;
        let mut pull = match pedal {
            Pedal::Gas => (power / v).min(spec.grip * 0.6) - power * v * v / top.cubed(),
            Pedal::Hold => 0.0,
            Pedal::Brake => -spec.grip * 0.9,
            Pedal::Follow => {
                let ball = &balls[step];
                ((follow_speed(&spec, ball, car.s + s) - v) * 3.0).clamp(-spec.grip * 0.9, 6.0)
            }
        };
        if s >= lands {
            pull -= spec.drag_on(w.road.under(x, car.s + s * if hills { way } else { 1.0 }, spec.half_width), v);
        }
        let before = (x, s);
        v = (v + pull * TICK).max(1.0);
        let mut across = sideways(car.kind, v, vx, x, line);
        if let Some(cycle) = &spec.cycle {
            // What the bend takes of it goes first.
            let at = car.s + s * way;
            let bend = w.road.curvature(at) * way * v * v * w.road.gain(x, at);
            let most = cycle.most(&spec, v, &Input::default());
            leans += ((across + bend).clamp(-most, most) - leans) * cycle.leant(v, TICK);
            across = leans - bend;
        }
        vx += across * TICK;
        x += vx * TICK;
        s += v * TICK * if x > HALF_ROAD { w.road.gain(x, car.s + s) } else { 1.0 };
        if hills && s >= lands && !car.kind.is_bike() && !w.road.is_dirt() {
            tipped = tipped.max(tips(w.road, x, car.s + s * way, spec.half_width));
        }
        if hills && s >= lands {
            let (from, to) = (car.s + before.1 * way, car.s + s * way);
            let far = match &spec.cycle {
                Some(c) => quarry::rides_off(w.road, x, from, to, v, c.springy),
                None => quarry::leaps(w.road, x, from, to, v),
            };
            if let Some(far) = far {
                if let Some(lip) = w.road.over_lip(x, from, to).filter(|_| !car.kind.is_bike()) {
                    tipped = tipped.max(tips(w.road, x, lip, spec.half_width));
                }
                lands = s + far;
            } else {
                let edge = w.road.floor(x, to) - w.road.floor(before.0, from);
                if edge > 1.0 && before.0 >= quarry::SIDE && x < quarry::SIDE {
                    // The rock beside the haul road.
                    (x, vx) = (before.0, 0.0);
                    cost += 0.8;
                } else if edge > 1.0 && way < 0.0 {
                    // The front of a ledge, from below.
                    return cost + now + 8.0 + the_rest(w, balls, step, s, 1.0, x, way);
                } else if edge < -2.0 && x >= quarry::SIDE {
                    cost += 0.8;
                }
            }
        }

        if let Some(ball) = balls.get(step + 1) {
            let was = balls[step].pos.s - car.s - before.1 - spec.half_length - BALL_RADIUS;
            let gap = ball.pos.s - car.s - s - spec.half_length - BALL_RADIUS;
            let tail = 2.0 * (spec.half_length + BALL_RADIUS);
            if (was < -tail) != (gap < -tail) && was < 0.0 && (ball.pos.x - x).abs() < spec.half_width + BALL_RADIUS {
                // It runs into the back of the car.
                cost += 8.0;
            }
            if gap <= 0.0 && gap < was && was > -spec.half_length {
                let part = (was / (was - gap).max(0.01)).clamp(0.0, 1.0);
                let mut c = Car { speed: v, yaw: (vx / v).clamp(-0.5, 0.5).arcsine(), drift: 0.0, spin: 0.0, ..*car };
                c.x = before.0 + (x - before.0) * part;
                c.s = ball.pos.s - spec.half_length - BALL_RADIUS + 0.05;
                let when = now - TICK * (1.0 - part);
                c.fall = Fall { y: w.road.floor(c.x, c.s), rise: 0.0 };
                return match hit(&c, ball, w.road, false) {
                    Some((after, meeting)) => {
                        cost + when + nudge(meeting) + after_shot(after, w.road) + behind(w, others, (c.x, c.s - car.s, v), when)
                    }
                    None => cost + when + OVERSHOT + (COURSE_LENGTH - ball.pos.s) / PACE,
                };
            }
        }

        for o in others {
            if o.hole && v > 40.0 && !(car.kind.is_bike() && way < 0.0) {
                // Fast enough to jump it. Going back a bike will be slowing down there.
                continue;
            }
            let (dx, ds) = (o.x + o.vx * now - x, o.s + o.vs * now - s);
            let bike = car.kind.is_bike();
            // A rider leans out over the side.
            let room = if bike { 0.7 } else { 0.25 };
            let (long, wide) = (o.half_length + spec.half_length + 0.6, o.half_width + spec.half_width + room);
            if ds.abs() < long && dx.abs() < wide {
                // Too close already, but getting away from it.
                let (dx0, ds0) = (o.x - car.x, o.s);
                if ds0.abs() < long && dx0.abs() < wide && dx.abs() > dx0.abs() {
                    continue;
                }
                // Coming up from behind, they brake; beside each other it is only a rub.
                let share = o.mass / (o.mass + spec.mass * 1.4) * 1.15;
                let lost = (v - o.vs).max(0.0) * share;
                let was_beside = (o.s + o.vs * (now - TICK) - before.1).abs() < o.half_length + spec.half_length;
                // Braking as well as they can, that is still a blow for somebody on a bike.
                let shoved = if ds < 0.0 { (o.vs - v - 6.0 * now).max(0.0) * share } else { 0.0 };
                let pain = if let Some(fall) = fall(w, v, lost.max(shoved)) {
                    fall
                } else if was_beside {
                    1.2
                } else if lost > spec.crash_speed {
                    // After that it takes a repair, if anything breaks at all.
                    if w.harm == Harm::Off { 5.0 } else { 11.0 }
                } else {
                    0.8 + lost * 0.12
                };
                // The further off, the more chance to think of something better.
                cost += pain / (1.0 + now * 0.35);
                v = (v - if was_beside { 2.0 } else { lost }).max(1.0);
                return cost + tipped + now + the_rest(w, balls, step, s, v, x, way);
            }
        }
    }
    cost + tipped + now + the_rest(w, balls, STEPS, s, v, x, way)
}

/// Seconds that a bike should lose right after a shot from this place at this speed, because of
/// what comes up behind the ball. A car only gets a dent there.
fn behind(w: &World, others: &[Other], (x, s, v): (f32, f32, f32), now: f32) -> f32 {
    let spec = w.car.kind.spec();
    if spec.cycle.is_none() {
        return 0.0;
    }
    let pains = others.iter().filter(|o| !o.hole).filter_map(|o| {
        let (dx, ds) = (o.x + o.vx * now - x, o.s + o.vs * now - s - o.half_length - spec.half_length);
        let left = ds / (v - o.vs).max(0.1);
        if ds < -2.0 || left > 1.6 {
            return None;
        }
        // As far as it gets out of the way by then.
        let swerves = 2.5 * (left - 0.25).max(0.0).squared();
        let inside = o.half_width + spec.half_width + 0.5 - (dx + o.vx * left).abs() - swerves;
        let lost = (v - o.vs).max(0.0) * o.mass / (o.mass + spec.mass * 1.4) * 1.15;
        (inside > 0.0).then(|| fall(w, v, lost)).flatten()
    });
    pains.fold(0.0, f32::max)
}

/// Seconds lost by a weak hit, which leaves the ball right in the way.
fn nudge(meeting: f32) -> f32 {
    (15.0 - meeting).max(0.0) * 1.2
}

/// Seconds from the end of a plan to the end of the course, roughly.
fn the_rest(w: &World, balls: &[Ball], step: usize, s: f32, v: f32, x: f32, way: f32) -> f32 {
    let Some(ball) = balls.get(step) else {
        let across = if w.mode == Mode::Golf { (x + 2.0).abs() * 0.05 } else { (TEE_X - x * way).max(0.0) * 0.05 };
        // Plans that ended early drive on as they are. Speed is worth as much as the
        // distance it takes to make up.
        let left = (STEPS - step) as f32 * TICK;
        return across + left - (s + v * (left + 3.0)) / 35.0;
    };
    let gap = ball.pos.s - w.car.s - s;
    let past = if gap < 0.0 { (4.0 - gap * 0.2).min(OVERSHOT) } else { 0.0 };
    let gap = gap.max(0.0);
    // Pulling with the same power all the way there.
    let spec = w.car.kind.spec();
    let power = spec.push * spec.top_speed * 0.1;
    let end = (v.cubed() + 3.0 * power * gap).cube_root().min(spec.top_speed * 0.8).max(v);
    let mean = if end > v + 0.1 { (end.cubed() - v.cubed()) / (end * end - v * v) / 1.5 } else { v };
    // When it catches up: with the ball still rolling, or where it stops.
    let faster = ball.vel.s - mean;
    let mut reach = (faster + (faster * faster + 2.0 * ROLL_SLOWDOWN * gap).sqrt()) / ROLL_SLOWDOWN;
    if reach > ball.vel.s / ROLL_SLOWDOWN {
        reach = (gap + ball.vel.s.max(0.0).squared() / (2.0 * ROLL_SLOWDOWN)) / mean;
    }
    let v = end;
    let rolling = (ball.vel.s - ROLL_SLOWDOWN * reach).max(0.0);
    let speed = rolling + 1.5 * (v - rolling).max(0.0);
    let from = ball.pos.s + (ball.vel.s.squared() - rolling.squared()).max(0.0) / (2.0 * ROLL_SLOWDOWN);
    let end = (from + speed * speed / (2.0 * ROLL_SLOWDOWN)).min(COURSE_LENGTH);
    // Getting in line with the ball takes time too, and has to come first.
    let line_up = (ball.pos.x - x).abs() / 3.5;
    reach + (line_up - reach).max(0.0) * 4.0 + (COURSE_LENGTH - end) / PACE + 8.0 + STROKE_SECONDS + past + nudge(v - rolling)
        + (TEE_X - x).max(0.0) * 0.2
        + (balls[STEPS].pos.x - x).abs() * 0.3
}

/// Seconds from a shot to the end of the course, the stroke included.
fn after_shot(mut ball: Ball, road: Road) -> f32 {
    let dt = 1.0 / 20.0;
    let mut seconds = 0.0;
    while seconds < 16.0 && (ball.vel.s.abs() > 6.0 || ball.pos.s > COURSE_LENGTH - 60.0) {
        seconds += dt;
        if ball.step(road, dt) == BallEvent::Holed {
            return STROKE_SECONDS + seconds;
        }
    }
    STROKE_SECONDS + 8.0 + (COURSE_LENGTH - ball.pos.s).max(0.0) / PACE
}

/// Whether something stands within `room` of the nose (1) or the tail (-1).
fn blocked(w: &World, end: f32, room: f32) -> bool {
    let car = &w.car;
    let (sin, cos) = car.heading().sine_cosine();
    let spec = car.kind.spec();
    (0..w.traffic.vehicles.len()).filter_map(|i| w.vehicle(i)).chain(w.solid_rivals()).any(|b| {
        let (dx, ds) = (b.x - car.x, b.s - car.s);
        let ahead = (dx * sin + ds * cos) * end;
        (0.0..spec.half_length + b.half_length + room).contains(&ahead)
            && (dx * cos - ds * sin).abs() < spec.half_width + b.half_width
    })
}

/// Somebody who came the other way waits right in front. They follow whoever backs away from them, for as long as it
/// takes, so it only backs up until its nose points past them.
fn nose_to_nose(w: &World) -> Option<Input> {
    let car = &w.car;
    let spec = car.kind.spec();
    let off = car.heading();
    // Long ones can't swing round in so little room, and shove or squeeze past.
    if car.kind.is_bike() || spec.half_length > 2.7 || car.speed.abs() > 7.0 || off.cosine() < 0.3 {
        return None;
    }
    let all = || w.near.iter().filter(|&&i| i != w.ride).filter_map(|&i| w.vehicle(i as usize));
    let room = |b: &Body| b.half_width + spec.half_width + 0.5;
    let them = all().find(|b| {
        let ahead = b.s - car.s - b.half_length - spec.half_length;
        b.yaw.cosine() < -0.7 && b.vs > -7.0 && b.vs < 0.5 && (0.0..9.0).contains(&ahead) && (b.x - car.x).abs() < room(b)
    })?;
    // Past them on the nearer side that is on the road and where nobody stands.
    let fits = |x: &f32| {
        let stands = |b: Body| b.vx.long_side(b.vs) < 1.0 && (b.x - x).abs() < b.half_width + spec.half_width && (-2.0..16.0).contains(&(b.s - car.s));
        w.road.keep_in(*x, car.s, spec.half_width + 0.3) == *x && !all().any(stands)
            && (w.road.floor(*x, car.s + 8.0) - car.fall.y).abs() < 0.3
    };
    let far = |x: &f32| (x - car.x).abs();
    let line = [them.x - room(&them) - 0.3, them.x + room(&them) + 0.3].into_iter().filter(fits).min_by(|a, b| far(a).order(&far(b)))?;
    let side = (line - car.x).sign();
    let gap = them.s - car.s - them.half_length - spec.half_length;
    let turned = off * side;
    // Every few seconds it tries anyway, or it would back away for ever where it can't swing round.
    let goes = w.tick / TICK_RATE % 12 > 8 || turned > 0.75 || gap > 8.0 || turned > 0.3 && car.gear > 0 && gap > 1.0 || blocked(w, -1.0, 1.5);
    if !goes {
        return Some(Input { brake: 0.7, steer: -side, ..Input::default() });
    }
    // Not in front of somebody who comes from behind there.
    let comes = |b: Body| {
        let behind = car.s - b.s;
        behind > 0.0 && b.vs > 3.0 && behind < b.vs * 2.0 + 8.0 && (b.x - line).abs() < b.half_width + spec.half_width
    };
    if all().any(comes) && (car.x - line).abs() > 1.0 {
        return Some(Input { handbrake: true, ..Input::default() });
    }
    let most = if car.speed < 5.0 { 0.6 * foot(car) } else { 0.0 };
    Some(Input { throttle: most, steer: (wrap(side * 0.9 - off) * 3.0).clamp(-1.0, 1.0), ..Input::default() })
}

/// How far a car facing `heading` (0 or pi) is from the lanes that go that way.
fn wrong_side(x: f32, heading: f32) -> f32 {
    let way = if heading.cosine() < 0.0 { -1.0 } else { 1.0 };
    (TEE_X - x * way).max(0.0)
}

/// What the pedals do in a `manoeuvre`. In reverse gear the brake is the gas.
#[derive(Clone, Copy, PartialEq)]
enum Feet {
    Gas,
    Brake,
    EaseOff,
    /// Gas and handbrake.
    Spin,
}

/// Long enough for a handbrake turn to come round.
const ALL_THE_WAY: f32 = 1.6;

/// What a `manoeuvre` is for.
#[derive(Clone, Copy, PartialEq)]
enum Goal {
    /// The ball, which is behind.
    Ball,
    /// Facing this way, 0 or pi.
    Way(f32),
}

/// Everything a move is judged by.
struct Scene<'a> {
    w: &'a World,
    around: Vec<Body>,
    goal: Goal,
    /// Where to reverse, if there is room.
    lane: Option<f32>,
}

/// Turning round, reversing and getting out of a jam. Tries a few moves on the real
/// handling and takes the one that leaves the least to do.
fn manoeuvre(w: &World, goal: Goal) -> Input {
    let car = &w.car;
    let spec = car.kind.spec();
    let around: Vec<Body> = (0..w.traffic.vehicles.len())
        .filter_map(|i| w.vehicle(i))
        .chain(w.solid_rivals())
        .filter(|b| (b.s - car.s).abs() < 110.0)
        .collect();
    // The gravel is clear of moving traffic, but not always of the ball or wrecks.
    let shoulder = HALF_ROAD - spec.half_width - 0.2;
    let free = |x: f32, from: f32, to: f32| {
        !around.iter().any(|b| {
            (from..to).contains(&b.s)
                && b.vs.abs() < 12.0
                && (b.x - x).abs() < b.half_width + spec.half_width + 0.1
        })
    };
    let ball = &w.ball.pos;
    let aside = ball.x - spec.half_width - BALL_RADIUS - 0.4;
    let past_ball = car.s < ball.s - spec.half_length || shoulder - ball.x > ball.x - aside
        || free(aside, ball.s - 14.0, (ball.s + 14.0).min(car.s));
    let boxed_in = blocked(w, -1.0, 3.0);
    let lane = [shoulder, car.x]
        .into_iter()
        .find(|&x| !boxed_in && past_ball && free(x, ball.s - backing_up(car.kind, (ball.x - car.x).abs()).0 - 15.0, car.s));
    let scene = Scene { w, around, goal, lane };
    let mut best = (f32::MAX, Input::default());
    // Nearly standing still it fancies another move every two seconds, to get out of
    // any jam it misjudges.
    let restless = if car.speed.abs() < 3.0 { 2.0 } else { 0.0 };
    let whim = |i: usize| (((w.clock / 2.0).floor() * 7.3 + i as f32 * 2.7).sine() * 91.7).fract().abs() * restless;
    use Feet::*;
    let moves = [
        (0.0, Gas, 0.0), (-1.0, Gas, 0.3), (1.0, Gas, 0.3),
        (0.0, Brake, 0.0), (-0.6, Brake, 0.3), (0.6, Brake, 0.3),
        (0.0, EaseOff, 0.0),
        (-1.0, Spin, 0.2), (1.0, Spin, 0.2), (-1.0, Spin, 0.8), (1.0, Spin, 0.8),
        (-1.0, Spin, ALL_THE_WAY), (1.0, Spin, ALL_THE_WAY),
    ];
    for (i, (steer, feet, hold)) in moves.into_iter().enumerate() {
        if feet == Spin && car.speed.abs() < 5.0 || feet == EaseOff && car.speed < 10.0 {
            continue;
        }
        let first = Input {
            steer,
            throttle: if matches!(feet, Gas | Spin) { 1.0 } else { 0.0 },
            brake: match feet {
                Brake => 1.0,
                EaseOff => 0.4,
                _ => 0.0,
            },
            handbrake: feet == Spin,
            ..Input::default()
        };
        let mut extra = whim(i);
        // Changing gear for nothing gets nowhere.
        if car.speed.abs() < 3.0 && (feet == Brake) != (car.gear < 0) {
            extra += 0.4;
        }
        // What works just as well without turning the wheel first should start now.
        if feet != Spin {
            extra += hold;
        }
        for goal in [0.0, PI] {
            if matches!(scene.goal, Goal::Way(way) if way != goal) {
                continue;
            }
            let cost = extra + scene.try_out(first, hold, goal);
            if cost < best.0 {
                best = (cost, if hold > 0.0 { eased(first, car) } else { scene.straighten(car, first, goal) });
            }
        }
    }
    best.1
}

impl Scene<'_> {
    /// Same pedals, but steering for a heading.
    fn straighten(&self, car: &Car, first: Input, goal: f32) -> Input {
        let mut goal = goal;
        if first.brake > 0.0 && goal == 0.0 {
            if let Some(lane) = self.lane {
                let spec = car.kind.spec();
                let ball = &self.w.ball.pos;
                let past = car.s - ball.s;
                let aside = spec.half_width + BALL_RADIUS + 0.4;
                let beside = past < spec.half_length + 14.0 && past > -spec.half_length - 1.0;
                let line = if beside && (lane - ball.x).abs() < aside { ball.x - aside } else { lane };
                let way = if car.speed > 0.0 { -1.0 } else { 1.0 };
                goal = way * ((car.x - line) * 0.12).clamp(-0.4, 0.4);
            }
        } else if first.brake == 0.0 {
            // Over to the side of the road that goes this way.
            let across = wrong_side(car.x, goal);
            goal += (across * 0.12).min(0.6);
        }
        let off = wrap(goal - car.heading());
        let steer = if car.speed < 0.0 {
            let gain = (8.0 / -car.speed).clamp(0.6, 2.5);
            (car.spin * 0.1 - off * gain).clamp(-1.0, 1.0)
        } else {
            car.steer_for(off * 3.0, self.w.weather)
        };
        let easy = if car.speed > 8.0 && off.abs() > 1.0 { 0.2 } else { foot(car) };
        Input { steer, handbrake: false, throttle: first.throttle * easy, ..first }
    }

    /// Seconds one move should cost: `first` for a while, then straightening up.
    fn try_out(&self, first: Input, hold: f32, goal: f32) -> f32 {
        let dt = 1.0 / 120.0;
        let w = self.w;
        let mut car = w.car;
        let start = car.body();
        let mut cost = 0.0;
        let mut now = 0.0;
        let mut pushed = false;
        // Since when a bike has been in somebody's way. They need a moment to notice.
        let mut noticed = vec![f32::MAX; if car.kind.is_bike() { self.around.len() } else { 0 }];
        for i in 0..264 {
            let round = hold == ALL_THE_WAY && wrap(goal - car.heading()).abs() < 1.0;
            let input = if now < hold && !round { eased(first, &car) } else { self.straighten(&car, first, goal) };
            now += dt;
            if let Some(blow) = car.step(input, false, w.road, w.harm, w.weather, dt) {
                cost += blow.lost * 0.1 + 0.3 * dt;
                if let Some(fall) = fall(w, car.speed.abs() + blow.lost, blow.lost) {
                    return cost + fall + self.left_to_do(&car);
                }
            }
            if car.balance().lost {
                return cost + fallen(w) + self.left_to_do(&car);
            }
            if i % 8 > 0 {
                continue;
            }
            let me = car.body();
            for (i, b) in self.around.iter().enumerate() {
                let mut there = Body { x: b.x + b.vx * now, s: b.s + b.vs * now, ..*b };
                if b.vs * (start.s - b.s) > 0.0 && (me.x - b.x).abs() < 2.4 && b.vs * me.vs > -12.0 * b.vs.abs() {
                    // Drivers brake for whoever is in their lane.
                    if let Some(since) = noticed.get_mut(i) {
                        *since = since.min(now + 0.4);
                        let braking = (now - *since).clamp(0.0, b.vs.abs() / 7.0);
                        there.vs -= 7.0 * braking * b.vs.sign();
                        there.s -= 3.5 * braking * braking * b.vs.sign();
                    } else {
                        let braking = now.min(b.vs.abs() / 7.0);
                        there.vs -= 7.0 * braking * b.vs.sign();
                        there.s = b.s + (b.vs + there.vs) * 0.5 * braking;
                    }
                }
                if start.touches(b).is_some() {
                    // Already touching: it may slide along, but not push deeper.
                    there.half_width -= 0.3;
                    there.half_length -= 0.3;
                }
                if me.touches(&there).is_none() {
                    continue;
                }
                let closing = (me.vx - there.vx).long_side(me.vs - there.vs);
                if (there.s - me.s) * me.vs < 0.0 || me.mass >= 1.7 * b.mass && car.speed.abs() > 3.0 {
                    // A push from behind does little harm, nor does ramming a lighter car.
                    if !pushed {
                        cost += 0.5 + closing * 0.08;
                    }
                    pushed = true;
                    continue;
                }
                if let Some(fall) = fall(w, car.speed.abs(), closing * b.mass / (b.mass + me.mass)) {
                    cost += fall;
                }
                car.speed = 0.0;
                return cost + 0.8 + (closing * 0.25).min(2.0) + self.left_to_do(&car) + self.nowhere(&car);
            }
            if self.goal == Goal::Ball && touch(&car, &w.ball, false).is_some_and(|(after, _)| after.vel.s < 8.0) {
                cost += 0.4;
            }
        }
        cost + self.left_to_do(&car) + self.nowhere(&car) + self.run_over(&car, now)
    }

    /// Seconds that a bike should lose because somebody comes up much faster than it goes by then.
    fn run_over(&self, car: &Car, now: f32) -> f32 {
        if !car.kind.is_bike() {
            return 0.0;
        }
        let me = car.body();
        let soon = self.around.iter().filter_map(|b| {
            let closing = (b.vs - me.vs) * b.vs.sign();
            let gap = (me.s - b.s - b.vs * now) * b.vs.sign() - b.half_length - me.half_length;
            let aside = (b.x + b.vx * now - me.x).abs() - b.half_width - me.half_width;
            // They would have to brake harder than they can.
            let harder = closing * closing / (2.0 * gap.max(0.5)) - 5.0;
            (gap > -4.0 && aside < 0.4 && closing > 6.0 && harder > 0.0).then(|| (harder / 5.0).min(1.0) * fallen(self.w))
        });
        soon.fold(0.0, f32::max)
    }

    /// Getting nowhere now means getting nowhere later.
    fn nowhere(&self, car: &Car) -> f32 {
        let start = &self.w.car;
        let moved = (car.x - start.x).long_side(car.s - start.s) + wrap(car.heading() - start.heading()).abs() * 3.0;
        (3.0 - moved).max(0.0)
    }

    /// Seconds from here until the car is ready to go for the ball again, roughly.
    fn left_to_do(&self, car: &Car) -> f32 {
        let turned = wrap(car.heading()).abs();
        let on = car.velocity_s();
        let across = |heading| wrong_side(car.x, heading) * 0.3;
        // Facing something that is not going anywhere is no place to start from.
        let half_width = car.kind.spec().half_width;
        let facing = car.heading().cosine();
        let stuck = self.around.iter().map(|b| {
            let (ahead, side) = ((b.s - car.s) * facing.sign(), (b.x - car.x).abs() / (b.half_width + half_width + 0.3));
            if b.vs * facing < 5.0 && (0.0..30.0).contains(&ahead) && side < 1.0 { 5.0 - ahead * 0.1 - side } else { 0.0 }
        });
        let stuck = stuck.fold(0.0, f32::max);
        if let Goal::Way(goal) = self.goal {
            let (turned, way) = if goal > 0.0 { (PI - turned, -1.0) } else { (turned, 1.0) };
            return turned * 2.0 + across(goal) - (car.s - self.w.car.s + on * 1.5) * way / 25.0 + stuck;
        }
        let past = car.s + car.kind.spec().half_length - self.w.ball.pos.s;
        let (run_up, backwards) = backing_up(car.kind, (self.w.ball.pos.x - car.x).abs());
        if past < -run_up && turned < 0.7 {
            return 0.0;
        }
        let reverse = (past + run_up).max(0.0) / backwards + turned * 1.2 + (on + 13.0).max(0.0) / 12.0
            + if self.lane.is_none() { 15.0 } else { 0.0 };
        let round = 4.0 + (past + turn_at(car.kind)).max(0.0) / 24.0 + (PI - turned) + across(PI) + (on + 24.0).max(0.0) / 16.0
            + if facing < 0.0 { stuck } else { 0.0 };
        reverse.min(round)
    }
}

/// Plays every run on as many threads as there are processors.
#[cfg(test)]
pub(crate) fn in_parallel<T: Sync, R: Send>(runs: &[T], play: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut results: Vec<(usize, R)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(run) = runs.get(i) else { return mine };
                        mine.push((i, play(run)));
                    }
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    results.sort_by_key(|r| r.0);
    results.into_iter().map(|r| r.1).collect()
}
