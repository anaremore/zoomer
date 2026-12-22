//! A simple player, used to check that courses can be finished and to demo them.
//!
//! It imagines a few dozen ways to drive the next seconds, each a line across the
//! road and a way to use the pedals, and takes the one that should cost the least
//! time. It remembers nothing between calls.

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
}

pub fn drive(w: &World) -> Input {
    if let Some(walker) = &w.foot {
        return walk(w, walker);
    }
    if wants_out(w) {
        let stopped = w.car.speed.abs() < 1.0;
        return Input { door: stopped, brake: f32::from(w.car.speed > 1.0), handbrake: true, ..Input::default() };
    }
    let car = &w.car;
    let spec = car.kind.spec();
    let golf = w.mode == Mode::Golf;
    // How far past the ball it is.
    let past = car.s + spec.half_length - w.ball.pos.s;
    let turned = wrap(car.heading()).abs();

    // Going back for the ball on the other side of the road, unless it rolls this way.
    let back = golf && turned > PI - 0.5 && past > -TURN_AT && car.s > ROAD_START + 35.0;
    // The ball counts as missed until there is room for a good swing. Slow and off to
    // one side there is no getting in line any more.
    let aside = (w.ball.pos.x - car.x).abs() - spec.half_width;
    let run_up = if car.gear < 0 && !blocked(w, -1.0, 4.0) {
        RUN_UP
    } else if car.speed < 6.0 && w.ball.vel.s < 4.0 {
        (aside * 1.5).clamp(8.0, 21.0)
    } else if car.speed < 10.0 {
        (aside * 1.5).clamp(0.0, 21.0)
    } else {
        0.0
    };
    // Rolling along beside or behind the car it only takes some braking.
    let rolling = w.ball.vel.s > 8.0 && past < 50.0 && turned < 0.5 && car.speed > 5.0;
    let missed = golf && past > -run_up && !rolling;
    let at_wall = car.speed < 2.0
        && car.heading().sine() * car.x.sign() > 0.15
        && car.x.abs() + car.extent(&spec).0 > HALF_ROAD - 0.5;
    let touching = car.speed < 2.0 && w.touched > 0.0;
    let jammed = car.speed < 3.0 && blocked(w, 1.0, if car.speed < 0.0 { 9.0 } else { 1.5 });
    if (missed || at_wall || touching || jammed || turned > 0.7) && !(back && car.speed > 6.0) {
        return manoeuvre(w, missed);
    }
    let way = if back { -1.0 } else { 1.0 };

    let (line, pedal) = plan(w, way, golf && !back);
    let rate = sideways(car.speed.max(3.0), car.velocity_x(), car.x, line)
        / car.speed.max(3.0);
    let bend = w.road.curvature(car.s + way * car.speed * 0.1) * way;
    let steer = car.steer_for(way * rate + bend * car.speed);

    // Slow down in time for the bends ahead, and to 26 m/s for turning round.
    let mut most = if back {
        (26.0_f32.squared() + 12.0 * (past + TURN_AT - 30.0).max(0.0)).sqrt()
    } else {
        f32::MAX
    };
    for i in 0..16 {
        let ahead = i as f32 * 12.0;
        let bend = w.road.curvature(car.s + ahead * way).abs();
        if bend > 0.0 {
            most = most.min((0.8 * spec.grip / bend + 2.0 * 11.0 * ahead).sqrt());
        }
    }
    let pedal = if pedal == Pedal::Follow {
        let faster = follow_speed(&spec, &w.ball, car.s) - car.speed;
        if faster > 0.5 { Pedal::Gas } else if faster > -1.5 { Pedal::Hold } else { Pedal::Brake }
    } else {
        pedal
    };
    let gas = pedal == Pedal::Gas && car.speed < most;
    Input {
        steer,
        throttle: if gas { 1.0 } else if pedal == Pedal::Hold { 0.4 } else { 0.0 },
        brake: if pedal == Pedal::Brake || car.speed > most + 1.0 { 1.0 } else { 0.0 },
        boost: gas && !back && w.boost > 0.05,
        ..Input::default()
    }
}

/// Whether it pays to stop and repair the car. A single broken part only does early on,
/// once the car has come to a halt anyway, and nothing does just before the end.
fn wants_out(w: &World) -> bool {
    if w.crashed > 0.0 || w.phase != Phase::Playing {
        return false;
    }
    let broken = w.car.damage.broken();
    let left = COURSE_LENGTH - w.car.s;
    let pays = broken > 1 && left > 600.0 || broken == 1 && left > 1800.0 && w.car.speed.abs() < 4.0;
    w.disabled() || pays && !boxed_in(w, &w.car.body())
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
    if w.work_at_hand().is_some_and(|p| !p.is_panel()) {
        return Input { fix: true, ..Input::default() };
    }
    // Looks don't matter to it.
    let damage = &w.car.damage;
    let far = |p: &Part| p.distance(&car, me);
    let work = Part::ALL.into_iter().filter(|p| !p.is_panel() && damage.step(*p) > 0);
    let next = work.min_by(|a, b| far(a).order(&far(b)));
    // A car that still drives need not wait for others to make room.
    let enough = next.is_none() || !w.disabled() && boxed_in(w, &car);
    if enough && w.at_hand() == Some(w.ride) {
        return Input { door: true, ..Input::default() };
    }
    let mut to = next.map_or((car.x, car.s), |part| around(&car, me, part));
    // Now and then it steps back from whoever stopped for it and is in the way.
    let waits = |i: usize| i != w.ride as usize && w.vehicle(i).is_some_and(|b| me.gap(&b) < 6.0 && b.vs.abs() < 1.0);
    if w.tick / TICK_RATE % 15 > 10 && w.loose.iter().any(|l| waits(l.vehicle as usize)) {
        to = (-car.x.sign() * 6.0, me.s);
    }
    let (x, s) = (to.0 - me.x, to.1 - me.s);
    let long = x.long_side(s).max(1.0);
    Input { walk: (x / long, s / long), run: long > 6.0, ..Input::default() }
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

/// Sideways acceleration that brings the car onto a line and settles it there.
fn sideways(speed: f32, vx: f32, x: f32, line: f32) -> f32 {
    let most = (speed * 0.4).min(8.0);
    let want = ((line - x) * 1.1).clamp(-most, most);
    ((want - vx) * 3.5).clamp(-7.0, 7.0)
}

/// Picks the line and the pedal that should cost the least time.
fn plan(w: &World, way: f32, playing: bool) -> (f32, Pedal) {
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
        })
        .filter(|o| o.s > -40.0 && o.s < 380.0)
        .collect();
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
        });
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
                for o in others.iter().filter(|o| !o.hole) {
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
    let edge = HALF_ROAD - spec.half_width - 0.25;
    let mut consider = |line: f32, wait: f32| {
        let line = line.clamp(-edge, edge);
        for pedal in [Pedal::Gas, Pedal::Hold, Pedal::Brake, Pedal::Follow] {
            if pedal == Pedal::Follow && (!playing || wait > 0.0) {
                continue;
            }
            let cost = imagine(w, &others, &balls, line, pedal, wait);
            if cost < best.0 {
                best = (cost, if wait > 0.0 { car.x } else { line }, pedal);
            }
        }
    };
    for i in -11..=11 {
        consider(i as f32 * 1.1, 0.0);
    }
    consider(car.x, 0.0);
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
fn imagine(w: &World, others: &[Other], balls: &[Ball], line: f32, pedal: Pedal, wait: f32) -> f32 {
    let car = &w.car;
    let spec = car.kind.spec();
    let (mut x, mut s, mut v, mut vx) = (car.x, 0.0, car.speed.max(1.0), car.velocity_x());
    let top = if w.boost > 0.1 { spec.boost_top_speed } else { spec.top_speed };
    let power = spec.push * spec.top_speed * if w.boost > 0.1 { 0.38 } else { 0.27 };
    let mut cost = (line - car.x).abs() * 0.004;
    let mut now = 0.0;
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
        if x.abs() + spec.half_width * 0.5 > ROUGH {
            pull -= (v - 18.0).max(0.0) * 1.2;
        }
        let before = (x, s);
        v = (v + pull * TICK).max(1.0);
        vx += sideways(v, vx, x, line) * TICK;
        x += vx * TICK;
        s += v * TICK;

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
                return match touch(&c, ball, false) {
                    Some((after, meeting)) => {
                        cost + when + nudge(meeting) + after_shot(after, w.road)
                    }
                    None => cost + when + OVERSHOT + (COURSE_LENGTH - ball.pos.s) / PACE,
                };
            }
        }

        for o in others {
            if o.hole && v > 40.0 {
                // Fast enough to jump it.
                continue;
            }
            let (dx, ds) = (o.x + o.vx * now - x, o.s + o.vs * now - s);
            let (long, wide) = (o.half_length + spec.half_length + 0.6, o.half_width + spec.half_width + 0.25);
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
                let pain = if was_beside {
                    1.2
                } else if lost > spec.crash_speed {
                    5.0
                } else {
                    0.8 + lost * 0.12
                };
                // The further off, the more chance to think of something better.
                cost += pain / (1.0 + now * 0.35);
                v = (v - if was_beside { 2.0 } else { lost }).max(1.0);
                return cost + now + the_rest(w, balls, step, s, v, x);
            }
        }
    }
    cost + now + the_rest(w, balls, STEPS, s, v, x)
}

/// Seconds lost by a weak hit, which leaves the ball right in the way.
fn nudge(meeting: f32) -> f32 {
    (15.0 - meeting).max(0.0) * 1.2
}

/// Seconds from the end of a plan to the end of the course, roughly.
fn the_rest(w: &World, balls: &[Ball], step: usize, s: f32, v: f32, x: f32) -> f32 {
    let Some(ball) = balls.get(step) else {
        let across = if w.mode == Mode::Golf { (x + 2.0).abs() * 0.05 } else { (TEE_X - x).max(0.0) * 0.05 };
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
    (0..w.traffic.vehicles.len()).filter_map(|i| w.vehicle(i)).any(|b| {
        let (dx, ds) = (b.x - car.x, b.s - car.s);
        let ahead = (dx * sin + ds * cos) * end;
        (0.0..spec.half_length + b.half_length + room).contains(&ahead)
            && (dx * cos - ds * sin).abs() < spec.half_width + b.half_width
    })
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

/// Everything a move is judged by.
struct Scene<'a> {
    w: &'a World,
    around: Vec<Body>,
    /// The ball is behind.
    missed: bool,
    /// Where to reverse, if there is room.
    lane: Option<f32>,
}

/// Turning round, reversing and getting out of a jam. Tries a few moves on the real
/// handling and takes the one that leaves the least to do.
fn manoeuvre(w: &World, missed: bool) -> Input {
    let car = &w.car;
    let spec = car.kind.spec();
    let around: Vec<Body> = (0..w.traffic.vehicles.len())
        .filter_map(|i| w.vehicle(i))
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
        .find(|&x| !boxed_in && past_ball && free(x, ball.s - RUN_UP - 15.0, car.s));
    let scene = Scene { w, around, missed, lane };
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
            if goal > 0.0 && !missed {
                continue;
            }
            let cost = extra + scene.try_out(first, hold, goal);
            if cost < best.0 {
                best = (cost, if hold > 0.0 { first } else { scene.straighten(car, first, goal) });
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
            car.steer_for(off * 3.0)
        };
        let easy = if car.speed > 8.0 && off.abs() > 1.0 { 0.2 } else { 1.0 };
        Input { steer, handbrake: false, throttle: first.throttle * easy, ..first }
    }

    /// Seconds one move should cost: `first` for a while, then straightening up.
    fn try_out(&self, first: Input, hold: f32, goal: f32) -> f32 {
        let dt = 1.0 / 60.0;
        let w = self.w;
        let mut car = w.car;
        let start = car.body();
        let mut cost = 0.0;
        let mut now = 0.0;
        let mut pushed = false;
        for i in 0..132 {
            let round = hold == ALL_THE_WAY && wrap(goal - car.heading()).abs() < 1.0;
            let input = if now < hold && !round { first } else { self.straighten(&car, first, goal) };
            now += dt;
            if let Some(blow) = car.step(input, false, w.road, w.harm, dt) {
                cost += blow.lost * 0.1 + 0.3 * dt;
            }
            if i % 4 > 0 {
                continue;
            }
            let me = car.body();
            for b in &self.around {
                let mut there = Body { x: b.x + b.vx * now, s: b.s + b.vs * now, ..*b };
                if b.vs * (start.s - b.s) > 0.0 && (me.x - b.x).abs() < 2.4 && b.vs * me.vs > -12.0 * b.vs.abs() {
                    // Drivers brake for whoever is in their lane.
                    let braking = now.min(b.vs.abs() / 7.0);
                    there.vs -= 7.0 * braking * b.vs.sign();
                    there.s = b.s + (b.vs + there.vs) * 0.5 * braking;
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
                car.speed = 0.0;
                return cost + 0.8 + (closing * 0.25).min(2.0) + self.left_to_do(&car) + self.nowhere(&car);
            }
            if self.missed && touch(&car, &w.ball, false).is_some_and(|(after, _)| after.vel.s < 8.0) {
                cost += 0.4;
            }
        }
        cost + self.left_to_do(&car) + self.nowhere(&car)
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
        if !self.missed {
            return turned * 2.0 + across(0.0) - (car.s - self.w.car.s + on * 1.5) / 25.0 + stuck;
        }
        let past = car.s + car.kind.spec().half_length - self.w.ball.pos.s;
        if past < -RUN_UP && turned < 0.7 {
            return 0.0;
        }
        let reverse = (past + RUN_UP).max(0.0) / 12.0 + turned * 1.2 + (on + 13.0).max(0.0) / 12.0
            + if self.lane.is_none() { 15.0 } else { 0.0 };
        let round = 4.0 + (past + TURN_AT).max(0.0) / 24.0 + (PI - turned) + across(PI) + (on + 24.0).max(0.0) / 16.0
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bot_finishes_races_and_never_touches_a_ball() {
        for seed in 0..12 {
            let mut w = World::with_mode(seed, 80.0, Mode::Race);
            let mut events = Vec::new();
            let mut input = Input::default();
            for i in 0..(150.0 / DT) as usize {
                if i % 8 == 0 {
                    input = drive(&w);
                }
                w.step(input, &mut events);
                if w.phase == Phase::Done {
                    break;
                }
            }
            assert_eq!(w.phase, Phase::Done, "seed {seed} got to {:.0} m", w.car.s);
            assert_eq!((w.strokes, w.score()), (0, w.clock));
            assert_eq!(events.iter().filter(|e| **e == Event::Finished).count(), 1);
        }
    }

    #[test]
    fn bot_finishes_every_seed_and_density() {
        let runs: Vec<_> = [50.0_f32, 80.0, 130.0]
            .into_iter()
            .flat_map(|d| (0..seeds(24)).map(move |s| (s, d)))
            .collect();
        // An unlucky round needs more than the usual 400 seconds. One that is stuck never ends.
        let results = in_parallel(&runs, |&(seed, d)| (seed, d, finish_within(World::new(seed, d), 600.0)));
        for density in [50.0, 80.0, 130.0] {
            let set: Vec<_> = results.iter().filter(|r| r.1 == density).map(|r| &r.2).collect();
            let mean = |f: fn(&World) -> f32| set.iter().map(|w| f(w)).sum::<f32>() / set.len() as f32;
            println!(
                "spacing {density}: time {:.1}s strokes {:.1} crashes {:.1} near misses {:.1} style {:.0} finished {}/{}",
                mean(|w| w.clock), mean(|w| w.strokes as f32), mean(|w| w.crashes as f32),
                mean(|w| w.near_misses as f32),
                mean(|w| w.style),
                set.iter().filter(|w| w.phase == Phase::Done).count(), set.len(),
            );
        }
        for (seed, density, w) in &results {
            assert!(
                w.phase == Phase::Done,
                "seed {seed} spacing {density}: car {:.0} ball {:?} strokes {}",
                w.car.s, w.ball, w.strokes
            );
        }
    }

    /// Every car gets to the end of every road, in both modes.
    #[test]
    fn every_car_finishes_every_road() {
        finishes_everywhere(Harm::Normal, seeds(4));
    }

    #[test]
    fn every_car_finishes_whether_or_not_it_breaks() {
        finishes_everywhere(Harm::Off, seeds(2));
        finishes_everywhere(Harm::Brutal, seeds(4));
    }

    fn finishes_everywhere(harm: Harm, each: u64) {
        let mut runs = Vec::new();
        for road in Road::ALL {
            for mode in [Mode::Golf, Mode::Race] {
                for kind in CarKind::ALL {
                    runs.extend((0..each).map(|seed| (road, mode, kind, seed)));
                }
            }
        }
        let worlds = in_parallel(&runs, |&(road, mode, kind, seed)| {
            // It is a poor golfer round bends, and sometimes needs a good deal longer.
            finish_within(World::with_mode(seed + 50, 80.0, mode).with_road(road).with_harm(harm).with_car(kind), 900.0)
        });
        let each = each as usize;
        for (run, worlds) in runs.chunks(each).zip(worlds.chunks(each)) {
            let mean = |f: fn(&World) -> f32| worlds.iter().map(f).sum::<f32>() / each as f32;
            println!(
                "{harm:?} {:?} {:?} {:?}: time {:.1} strokes {:.1} crashes {:.1}",
                run[0].0, run[0].1, run[0].2,
                mean(|w| w.clock), mean(|w| w.strokes as f32), mean(|w| w.crashes as f32),
            );
        }
        let stuck: Vec<_> = runs.iter().zip(&worlds).filter(|(_, w)| w.phase != Phase::Done).collect();
        for (run, w) in &stuck {
            println!("{run:?} is stuck: car {:.0} ball {:?}", w.car.s, w.ball.pos);
        }
        assert!(stuck.is_empty(), "{} runs got stuck with {harm:?}", stuck.len());
    }

    /// No car may be a clear winner or a trap, in either mode.
    #[test]
    fn garage_is_balanced_in_golf() {
        check_balance(Mode::Golf);
    }

    #[test]
    fn garage_is_balanced_in_races() {
        check_balance(Mode::Race);
    }

    fn check_balance(mode: Mode) {
        // Races are short, and luck in traffic counts for more in them. What breaks adds
        // some to both.
        let count = seeds(if mode == Mode::Race { 128 } else { 64 });
        let runs: Vec<_> =
            CarKind::ALL.into_iter().flat_map(|kind| (0..count).map(move |s| (kind, s))).collect();
        let worlds = in_parallel(&runs, |&(kind, s)| finish(World::with_mode(s, 80.0, mode).with_car(kind)));
        let mut scores = Vec::new();
        for (kind, runs) in CarKind::ALL.into_iter().zip(worlds.chunks(count as usize)) {
            let mean = |f: fn(&World) -> f32| runs.iter().map(f).sum::<f32>() / count as f32;
            println!(
                "{mode:?} {kind:?}: score {:.1} time {:.1} strokes {:.1} crashes {:.1} finished {}/{count}",
                mean(|w| w.score()), mean(|w| w.clock),
                mean(|w| w.strokes as f32), mean(|w| w.crashes as f32),
                runs.iter().filter(|w| w.phase == Phase::Done).count(),
            );
            scores.push(mean(|w| w.score()));
        }
        assert!(worlds.iter().all(|w| w.phase == Phase::Done), "somebody got stuck");
        let average = scores.iter().sum::<f32>() / scores.len() as f32;
        for (kind, score) in CarKind::ALL.into_iter().zip(scores) {
            let off = score / average - 1.0;
            assert!(off.abs() < 0.08, "{mode:?} {kind:?} is {:.0}% off", off * 100.0);
        }
    }

    #[test]
    fn turns_round_quickly() {
        for kind in CarKind::ALL {
            for back in [true, false] {
                let mut slowest = 0.0_f32;
                let mut sum = 0.0;
                for speed in [2.0, 12.0, 20.0, 30.0] {
                    for x in [-10.0, -5.0, 0.0, 5.0, 10.0] {
                        let mut w = World::new(1, 500.0).with_car(kind);
                        w.phase = Phase::Playing;
                        w.traffic.vehicles.clear();
                        w.loose.clear();
                        w.slots.clear();
                        w.ball.teed = true;
                        (w.car.x, w.car.s, w.car.speed) = (x, 1000.0, speed);
                        w.ball.pos.s = if back { 800.0 } else { 1200.0 };
                        w.car.yaw = if back { 0.0 } else { PI };
                        let mut input = Input::default();
                        let mut seconds = 0.0;
                        for i in 0..(25.0 / DT) as usize {
                            if i % 8 == 0 {
                                input = drive(&w);
                            }
                            w.step(input, &mut Vec::new());
                            seconds = i as f32 * DT;
                            let goal = if back { PI } else { 0.0 };
                            if wrap(w.car.yaw - goal).abs() < 0.25 && w.car.drift.abs() < 0.1 && w.car.speed > 8.0 {
                                break;
                            }
                        }
                        sum += seconds;
                        slowest = slowest.max(seconds);
                    }
                }
                let mean = sum / 20.0;
                println!("{kind:?} faces {} in {mean:.1} s, at most {slowest:.1} s", if back { "back" } else { "on" });
                assert!(mean < 10.0, "{kind:?} takes {mean} s to turn");
            }
        }
    }

    #[test]
    #[ignore = "prints how often cars break down, for working on the damage"]
    fn breakdowns() {
        let runs: Vec<_> = CarKind::ALL
            .into_iter()
            .flat_map(|kind| (0..seeds(32)).flat_map(move |s| [(kind, s, Mode::Golf), (kind, s, Mode::Race)]))
            .collect();
        let harm = std::env::var("HARM").map_or(Harm::Normal, |h| Harm::from_index(h.parse().unwrap()));
        let results = in_parallel(&runs, |&(kind, seed, mode)| {
            let mut w = World::with_mode(seed, 80.0, mode).with_harm(harm).with_car(kind);
            let (mut input, mut broken, mut on_foot, mut thrown) = (Input::default(), 0, 0, 0);
            for i in 0..(400.0 / DT) as usize {
                if i % 8 == 0 {
                    input = drive(&w);
                }
                let mut events = Vec::new();
                w.step(input, &mut events);
                broken += events.iter().filter(|e| **e == Event::Disabled).count();
                thrown += events.iter().filter(|e| matches!(e, Event::Thrown(_))).count();
                on_foot += usize::from(w.foot.is_some());
                if w.phase == Phase::Done {
                    break;
                }
            }
            (w, broken, on_foot as f32 * DT, thrown)
        });
        for mode in [Mode::Golf, Mode::Race] {
            for kind in CarKind::ALL {
                let set: Vec<_> =
                    runs.iter().zip(&results).filter(|(r, _)| r.0 == kind && r.2 == mode).map(|(_, r)| r).collect();
                let n = set.len() as f32;
                println!(
                    "{mode:?} {kind:?}: {:.2} breakdowns, {:.1} s on foot, {:.2} times knocked over, {:.0} s in all",
                    set.iter().map(|r| r.1).sum::<usize>() as f32 / n,
                    set.iter().map(|r| r.2).sum::<f32>() / n,
                    set.iter().map(|r| r.3).sum::<usize>() as f32 / n,
                    set.iter().map(|r| r.0.clock).sum::<f32>() / n,
                );
            }
        }
        for (run, (w, broken, on_foot, _)) in runs.iter().zip(&results).filter(|(_, r)| r.0.phase != Phase::Done) {
            println!(
                "stuck {run:?}: {broken} breakdowns, {on_foot:.0} s on foot, {:?}, at {:.1} {:.0}, {:?}, car {:?}",
                w.car.damage, w.car.x, w.car.s, w.foot, w.vehicle(w.ride as usize)
            );
        }
    }

    #[test]
    #[ignore = "prints one round, for working on the bot"]
    fn watch() {
        let seed = std::env::var("SEED").map_or(3, |s| s.parse().unwrap());
        let mode = if std::env::var_os("RACE").is_some() { Mode::Race } else { Mode::Golf };
        let kind = CarKind::from_index(std::env::var("CAR").map_or(0, |c| c.parse().unwrap()));
        let spacing = std::env::var("SPACING").map_or(80.0, |s| s.parse().unwrap());
        let road = Road::from_index(std::env::var("ROAD").map_or(0, |r| r.parse().unwrap()));
        let harm = std::env::var("HARM").map_or(Harm::Normal, |h| Harm::from_index(h.parse().unwrap()));
        let mut w = World::with_mode(seed, spacing, mode).with_road(road).with_harm(harm).with_car(kind);
        let mut input = Input::default();
        for i in 0..(400.0 / DT) as usize {
            if i % 8 == 0 {
                input = drive(&w);
            }
            w.step(input, &mut Vec::new());
            if w.phase == Phase::Done {
                break;
            }
            if i % 240 == 0 {
                println!(
                    "{:4.0}s car s{:5.0} x{:5.1} v{:4.0} yaw{:5.2} | ball s{:5.0} x{:5.1} v{:4.0} | steer{:5.2} gas{:.0} brake{:.0} strokes {} crash {:.1} gear {} drift {:.2} spin {:.2} pull {:.0}",
                    w.clock, w.car.s, w.car.x, w.car.speed, w.car.yaw, w.ball.pos.s, w.ball.pos.x,
                    w.ball.vel.s, input.steer, input.throttle, input.brake, w.strokes, w.crashed, w.car.gear, w.car.drift, w.car.spin, w.car.pull.0
                );
                if let (Some(f), Some(car)) = (&w.foot, w.vehicle(w.ride as usize)) {
                    println!(
                        "        on foot at s{:5.1} x{:5.1} {:?}, car s{:5.1} x{:5.1} yaw{:5.2}, mending {:?} {:.0}%, walk {:.1?} {:?}",
                        f.s, f.x, f.act, car.s, car.x, car.yaw, w.mending, w.fixing * 100.0, input.walk, w.car.damage
                    );
                }
                // What is in the way, for a car that gets nowhere.
                for i in (0..w.traffic.vehicles.len()).filter(|_| w.car.speed.abs() < 1.0) {
                    let Some(b) = w.vehicle(i).filter(|b| (b.s - w.car.s).abs() < 12.0) else { continue };
                    let loose = w.loose_at(i).map(|l| l.wrecked);
                    println!("        {:?} s{:5.0} x{:5.1} yaw{:5.2} v{:5.1} {loose:?}", w.traffic.vehicles[i].kind, b.s, b.x, b.yaw, b.vs);
                }
            }
        }
    }

    /// How many rounds to play. `SEEDS=4` gives a quick answer while tuning.
    fn seeds(all: u64) -> u64 {
        std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(all)
    }

    fn play(seed: u64, density: f32) -> World {
        finish(World::new(seed, density))
    }

    fn finish(w: World) -> World {
        finish_within(w, 400.0)
    }

    fn finish_within(mut w: World, seconds: f32) -> World {
        let mut input = Input::default();
        for i in 0..(seconds / DT) as usize {
            if i % 8 == 0 {
                input = drive(&w);
            }
            w.step(input, &mut Vec::new());
            if w.phase == Phase::Done {
                break;
            }
        }
        w
    }
}
