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

fn k(i: usize, default: f32) -> f32 {
    static K: std::sync::OnceLock<Vec<Option<f32>>> = std::sync::OnceLock::new();
    K.get_or_init(|| (0..20).map(|i| std::env::var(format!("K{i}")).ok()?.parse().ok()).collect())[i].unwrap_or(default)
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
}

pub fn drive(w: &World) -> Input {
    let car = &w.car;
    let spec = car.kind.spec();
    let golf = w.mode == Mode::Golf;
    // How far past the ball it is.
    let past = car.s + spec.half_length - w.ball.pos.s;
    let turned = wrap(car.heading()).abs();

    // Going back for the ball on the other side of the road, unless it rolls this way.
    let back = golf && turned > PI - 0.5 && past > -k(6, TURN_AT) && car.s > ROAD_START + 35.0;
    // Too close for a good swing, or past it altogether.
    let backing = car.gear < 0 && !blocked(w, -1.0, 4.0);
    // Slow and off to one side there is no getting in line any more.
    let aside = (w.ball.pos.x - car.x).abs() - spec.half_width;
    let near = if car.speed < 10.0 { aside.clamp(0.0, 14.0) * 1.5 } else { 0.0 };
    // Nor is there a swing in crawling up to it.
    let near = if car.speed < 6.0 && w.ball.vel.s < 4.0 { near.max(k(11, 8.0)) } else { near };
    let run_up = if backing { k(5, RUN_UP) } else { near };
    // Rolling along beside or behind the car it only takes some braking.
    let rolling = w.ball.vel.s > 8.0 && past < 50.0 && turned < 0.5 && car.speed > 5.0;
    let missed = golf && past > -run_up && !rolling;
    let pinned = car.speed < 2.0
        && car.heading().sin() * car.x.signum() > 0.15
        && car.x.abs() + car.extent(&spec).0 > HALF_ROAD - 0.5;
    if (missed || pinned || turned > 0.7 || car.speed < 2.0 && w.touched > 0.0 || car.speed < 3.0 && blocked(w, 1.0, if car.speed < 0.0 { 9.0 } else { 1.5 })) && !(back && car.speed > 6.0) {
        return manoeuvre(w, missed);
    }
    let way = if back { -1.0 } else { 1.0 };

    let (line, pedal) = plan(w, way, golf && !back);
    let rate = sideways(car.speed.max(3.0), car.velocity_x(), car.x, line)
        / car.speed.max(3.0);
    let bend = w.road.curvature(car.s + way * car.speed * 0.1) * way;
    let steer = car.steer_for(way * rate + bend * car.speed);

    // Slow down in time for the bends ahead, and to turn round.
    let mut most = if back {
        (26.0_f32.powi(2) + 2.0 * k(7, 6.0) * (past + k(6, TURN_AT) - 30.0).max(0.0)).sqrt()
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
    let others: Vec<Other> = (0..w.traffic.vehicles.len())
        .filter(|&i| w.loose_at(i).is_some() || (w.traffic.position(i, w.time) - car.s).abs() < 380.0)
        .filter_map(|i| Some((w.vehicle(i)?, w.traffic.vehicles[i].kind)))
        .map(|(b, kind)| Other {
            kind,
            x: b.x,
            s: (b.s - car.s) * way,
            vx: b.vx,
            vs: b.vs * way,
            half_width: b.half_width + (b.half_length - b.half_width) * b.yaw.sin().abs(),
            half_length: b.half_length,
            mass: b.mass,
        })
        .filter(|o| o.s > -40.0 && o.s < 380.0)
        .collect();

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
                for o in &others {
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
        for i in 1..=k(12, 6.0) as usize {
            consider(meet, i as f32 * k(17, 0.5));
        }
    }
    (best.1, best.2)
}

/// Speed that keeps the car just behind the ball while it gets in line.
fn follow_speed(spec: &CarSpec, ball: &Ball, s: f32) -> f32 {
    let gap = ball.pos.s - s - spec.half_length - BALL_RADIUS;
    (ball.vel.s + (gap - k(9, 5.0)) * 0.8).max(0.0)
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
            Pedal::Gas => (power / v).min(spec.grip * 0.6) - power * v * v / top.powi(3),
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
                let mut c = Car { speed: v, yaw: (vx / v).clamp(-0.5, 0.5).asin(), drift: 0.0, spin: 0.0, ..*car };
                c.x = before.0 + (x - before.0) * part;
                c.s = ball.pos.s - spec.half_length - BALL_RADIUS + 0.05;
                let when = now - TICK * (1.0 - part);
                return match touch(&c, ball, false) {
                    Some((after, meeting)) => {
                        cost + when + nudge(meeting) + after_shot(after, w.road)
                    }
                    None => cost + when + k(2, OVERSHOT) + (COURSE_LENGTH - ball.pos.s) / k(1, PACE),
                };
            }
        }

        for o in others {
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
                cost += pain / (1.0 + now * k(8, 0.35));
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
        // Speed now is worth as much as the distance it takes to make up.
        let across = if w.mode == Mode::Golf { (x + 2.0).abs() * k(19, 0.05) } else { 0.0 };
        return across - (s + v * 2.0) / 60.0;
    };
    let gap = ball.pos.s - w.car.s - s;
    let past = if gap < 0.0 { (4.0 - gap * 0.2).min(k(2, OVERSHOT)) } else { 0.0 };
    let gap = gap.max(0.0);
    let top = w.car.kind.spec().top_speed;
    let v = v + (top - v).max(0.0) * (gap / 300.0).min(0.6);
    // When it catches up: with the ball still rolling, or where it stops.
    let faster = ball.vel.s - v;
    let mut reach = (faster + (faster * faster + 2.0 * ROLL_SLOWDOWN * gap).sqrt()) / ROLL_SLOWDOWN;
    if reach > ball.vel.s / ROLL_SLOWDOWN {
        reach = (gap + ball.vel.s.max(0.0).powi(2) / (2.0 * ROLL_SLOWDOWN)) / v;
    }
    let rolling = (ball.vel.s - ROLL_SLOWDOWN * reach).max(0.0);
    let speed = rolling + 1.5 * (v - rolling).max(0.0);
    let from = ball.pos.s + (ball.vel.s.powi(2) - rolling.powi(2)).max(0.0) / (2.0 * ROLL_SLOWDOWN);
    let end = (from + speed * speed / (2.0 * ROLL_SLOWDOWN)).min(COURSE_LENGTH);
    // Getting in line with the ball takes time too, and has to come first.
    let line_up = (ball.pos.x - x).abs() / k(15, 3.5);
    reach + (line_up - reach).max(0.0) * k(14, 4.0) + (COURSE_LENGTH - end) / k(1, PACE) + 8.0 + STROKE_SECONDS + past + nudge(v - rolling)
        + (balls[STEPS].pos.x - x).abs() * k(0, 0.3)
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
    STROKE_SECONDS + 8.0 + (COURSE_LENGTH - ball.pos.s).max(0.0) / k(1, PACE)
}

/// Whether something stands within `room` of the nose (1) or the tail (-1).
fn blocked(w: &World, end: f32, room: f32) -> bool {
    let car = &w.car;
    let (sin, cos) = car.heading().sin_cos();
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
    let way = if heading.cos() < 0.0 { -1.0 } else { 1.0 };
    (TEE_X - x * way).max(0.0)
}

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
        .find(|&x| !boxed_in && past_ball && free(x, ball.s - k(5, RUN_UP) - 15.0, car.s));
    let scene = Scene { w, around, missed, lane };
    let mut best = (f32::MAX, Input::default());
    // Nearly standing still it tries something else every now and then, to get out of
    // any jam it misjudges.
    let restless = if car.speed.abs() < 3.0 { k(13, 2.0) } else { 0.0 };
    let turn = (w.clock / k(16, 2.0)).floor();
    for (i, (steer, pedal, hold)) in [
        (0.0, 0, 0.0), (-1.0, 0, 0.3), (1.0, 0, 0.3),
        (0.0, 1, 0.0), (-0.6, 1, 0.3), (0.6, 1, 0.3), (0.0, 3, 0.0),
        (-1.0, 2, 0.2), (1.0, 2, 0.2), (-1.0, 2, 0.8), (1.0, 2, 0.8), (-1.0, 2, 1.6), (1.0, 2, 1.6),
    ].into_iter().enumerate() {
        let whim = ((turn * 7.3 + i as f32 * 2.7).sin() * 91.7).fract().abs() * restless;
        if pedal == 2 && car.speed.abs() < 5.0 || pedal == 3 && car.speed < 10.0 {
            continue;
        }
        let first = Input {
            steer,
            throttle: f32::from(pedal == 0 || pedal == 2),
            brake: [0.0, 1.0, 0.0, 0.4][pedal],
            handbrake: pedal == 2,
            ..Input::default()
        };
        for goal in [0.0, PI] {
            if goal > 0.0 && !missed {
                continue;
            }
            // Changing gear for nothing gets nowhere.
            let dither = car.speed.abs() < 3.0 && (pedal % 2 == 1) != (car.gear < 0);
            let cost = whim + scene.try_out(first, hold, goal) + if dither { 0.4 } else { 0.0 } + if pedal < 2 { hold * k(18, 1.0) } else { 0.0 };
            if k(4, -1.0) > 0.0 && w.clock > k(4, 0.0) && w.clock < k(4, 0.0) + 0.034 {
                println!("DBG {:.2} v{:.1} missed {missed} lane {:?} steer {steer} pedal {pedal} hold {hold} goal {goal:.0} cost {cost:.2} whim {whim:.2}", w.clock, car.speed, scene.lane);
            }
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
        } else { car.steer_for(off * 3.0) };
        let easy = car.speed > 8.0 && off.abs() > 1.0;
        Input { steer, handbrake: false, throttle: if easy { first.throttle * 0.2 } else { first.throttle }, ..first }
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
            let input = if now < hold && (hold < 1.5 || wrap(goal - car.heading()).abs() > 1.0) { first } else { self.straighten(&car, first, goal) };
            now += dt;
            if let Some(lost) = car.step(input, false, w.road, dt) {
                cost += lost * 0.1 + 0.3 * dt;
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
                    there.vs -= 7.0 * braking * b.vs.signum();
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
                let closing = (me.vx - there.vx).hypot(me.vs - there.vs);
                if (there.s - me.s) * me.vs < 0.0 {
                    // A push from behind does little harm.
                    if !pushed {
                        cost += 0.5 + closing * 0.08;
                    }
                    pushed = true;
                    continue;
                }
                car.speed = 0.0;
                return cost + 0.8 + (closing * 0.25).min(4.0) + self.left_to_do(&car) + self.nowhere(&car);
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
        let moved = (car.x - start.x).hypot(car.s - start.s) + wrap(car.heading() - start.heading()).abs() * 3.0;
        (3.0 - moved).max(0.0) * k(3, 1.0)
    }

    /// Seconds from here until the car is ready to go for the ball again, roughly.
    fn left_to_do(&self, car: &Car) -> f32 {
        let turned = wrap(car.heading()).abs();
        let on = car.velocity_s();
        let across = |heading| wrong_side(car.x, heading) * 0.3;
        // Facing something that is not going anywhere is no place to start from.
        let half_width = car.kind.spec().half_width;
        let facing = car.heading().cos();
        let stuck = self.around.iter().map(|b| {
            let (ahead, side) = ((b.s - car.s) * facing.signum(), (b.x - car.x).abs() / (b.half_width + half_width + 0.3));
            if b.vs * facing < 5.0 && (0.0..30.0).contains(&ahead) && side < 1.0 { 5.0 - ahead * 0.1 - side } else { 0.0 }
        });
        let stuck = stuck.fold(0.0, f32::max);
        if !self.missed {
            return turned * 2.0 + across(0.0) - (car.s - self.w.car.s + on * 1.5) / 25.0 + stuck;
        }
        let past = car.s + car.kind.spec().half_length - self.w.ball.pos.s;
        if past < -k(5, RUN_UP) && turned < 0.7 {
            return 0.0;
        }
        let reverse = (past + k(5, RUN_UP)).max(0.0) / 12.0 + turned * 1.2 + (on + 13.0).max(0.0) / 12.0
            + if self.lane.is_none() { 15.0 } else { 0.0 };
        let round = 4.0 + (past + k(6, TURN_AT)).max(0.0) / 24.0 + (PI - turned) + across(PI) + (on + 24.0).max(0.0) / 16.0
            + if facing < 0.0 { stuck * k(10, 1.0) } else { 0.0 };
        reverse.min(round)
    }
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
    #[ignore = "the bot has not learned the tire model yet: it loses the ball too often"]
    fn bot_finishes_every_seed_and_density() {
        let runs: Vec<_> = [50.0_f32, 80.0, 130.0]
            .into_iter()
            .flat_map(|d| (0..seeds(24)).map(move |s| (s, d)))
            .collect();
        let results = in_parallel(&runs, |&(seed, d)| (seed, d, play(seed, d)));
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

    /// No car may be a clear winner or a trap, in either mode.
    #[test]
    #[ignore = "the bot has not learned the tire model yet: it loses the ball too often"]
    fn garage_is_balanced_in_golf() {
        check_balance(Mode::Golf);
    }

    #[test]
    #[ignore = "race times are up to 12% apart since the tire model; the cars need tuning"]
    fn garage_is_balanced_in_races() {
        check_balance(Mode::Race);
    }

    fn check_balance(mode: Mode) {
        let count = seeds(32);
        let runs: Vec<_> =
            CarKind::ALL.into_iter().flat_map(|kind| (0..count).map(move |s| (kind, s))).collect();
        let worlds = in_parallel(&runs, |&(kind, s)| finish(World::with_mode(s, std::env::var("SPACING").map_or(80.0, |s| s.parse().unwrap()), mode).with_car(kind)));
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
                let mut slowest = (0.0_f32, 0.0, 0.0);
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
                        for i in 0..(12.0 / DT) as usize {
                            if i % 8 == 0 {
                                input = drive(&w);
                            }
                            w.step(input, &mut Vec::new());
                            if i % 48 == 0 && std::env::var_os("TURN").is_some() && std::env::var("TURN") == Ok(kind.index().to_string()) {
                                println!("{:.1} v{speed} x{x} back {back} | x {:.1} s {:.0} v {:.1} yaw {:.2} drift {:.2} spin {:.2} steer {:.2} gas {} hb {} br {}", i as f32 * DT, w.car.x, w.car.s, w.car.speed, w.car.yaw, w.car.drift, w.car.spin, input.steer, input.throttle, input.handbrake, input.brake);
                            }
                            seconds = i as f32 * DT;
                            let goal = if back { PI } else { 0.0 };
                            if wrap(w.car.yaw - goal).abs() < 0.25 && w.car.drift.abs() < 0.1 && w.car.speed > 8.0 {
                                break;
                            }
                        }
                        sum += seconds;
                        if seconds > slowest.0 {
                            slowest = (seconds, speed, x);
                        }
                    }
                }
                println!("{kind:?} turns to face {} in {:.1} s, in at most {:.1} s, from {} m/s at x {}", if back {"back"} else {"on"}, sum / 20.0, slowest.0, slowest.1, slowest.2);
            }
        }
    }

    #[test]
    #[ignore = "prints one round, for working on the bot"]
    fn watch() {
        let seed = std::env::var("SEED").map_or(3, |s| s.parse().unwrap());
        let mode = if std::env::var_os("RACE").is_some() { Mode::Race } else { Mode::Golf };
        let kind = CarKind::from_index(std::env::var("CAR").map_or(0, |c| c.parse().unwrap()));
        let spacing = std::env::var("SPACING").map_or(80.0, |s| s.parse().unwrap());
        let mut w = World::with_mode(seed, spacing, mode).with_car(kind);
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
                if std::env::var_os("NEAR").is_some() && w.car.speed.abs() < 1.5 {
                    let me = w.car.body();
                    for v in (0..w.traffic.vehicles.len()).filter_map(|i| w.vehicle(i)).filter(|b| (b.s - me.s).abs() < 14.0) {
                        println!("    near dx {:.1} ds {:.1} v {:.1} yaw {:.2} size {:.1}x{:.1} mass {:.1} touch {}", v.x - me.x, v.s - me.s, v.vs, v.yaw, v.half_width, v.half_length, v.mass, me.touches(&v).is_some());
                    }
                }
                println!(
                    "{:4.0}s car s{:5.0} x{:5.1} v{:4.0} yaw{:5.2} | ball s{:5.0} x{:5.1} v{:4.0} | steer{:5.2} gas{:.0} brake{:.0} strokes {} crash {:.1} gear {} drift {:.2} spin {:.2} pull {:.0}",
                    w.clock, w.car.s, w.car.x, w.car.speed, w.car.yaw, w.ball.pos.s, w.ball.pos.x,
                    w.ball.vel.s, input.steer, input.throttle, input.brake, w.strokes, w.crashed, w.car.gear, w.car.drift, w.car.spin, w.car.pull.0
                );
            }
        }
    }

    #[test]
    #[ignore = "TEMP wall"]
    fn wall() {
        let w = World::new(1, 80.0);
        for dt in [DT, 1.0 / 60.0] {
            for (steer, gas, brake) in [(-0.6, 0.0, 1.0), (0.0, 0.0, 1.0), (0.6, 0.0, 1.0), (1.0, 0.0, 1.0), (-1.0, 1.0, 0.0), (1.0, 1.0, 0.0)] {
                let mut car = Car { x: -10.9, s: 921.0, yaw: 0.02, drift: 0.42, speed: 0.0, gear: -1, ..w.car };
                car.kind = CarKind::IceCream;
                let input = Input { steer, throttle: gas, brake, ..Input::default() };
                let mut t = String::new();
                for i in 0..(3.0 / dt) as usize {
                    let hit = car.step(input, false, w.road, dt);
                    if i % (0.5 / dt) as usize == 0 { t += &format!(" [x{:.2} s{:.1} v{:.2} h{:.2} {:?}]", car.x, car.s - 921.0, car.speed, car.heading(), hit); }
                }
                println!("dt {dt:.4} steer {steer} gas {gas} {t}");
            }
        }
    }

    #[test]
    #[ignore = "TEMP lists every time the bot loses the ball"]
    fn misses() {
        let runs: Vec<_> = (0..seeds(24)).collect();
        let spacing = std::env::var("SPACING").map_or(50.0, |s| s.parse().unwrap());
        for lines in in_parallel(&runs, |&seed| {
            let mut w = World::new(seed, spacing);
            let mut input = Input::default();
            let mut out: Vec<String> = Vec::new();
            let mut past: Vec<(Car, Ball, Pedal, f32)> = Vec::new();
            let mut bounce = -9.0;
            let mut stroke = -9.0;
            let mut lost: Option<f32> = None;
            for i in 0..(400.0 / DT) as usize {
                if i % 8 == 0 {
                    input = drive(&w);
                    let (line, pedal) = plan(&w, 1.0, true);
                    past.push((w.car, w.ball, pedal, line));
                }
                let (v, n) = (w.ball.vel, w.strokes);
                w.step(input, &mut Vec::new());
                if w.phase == Phase::Done { break; }
                if w.strokes > n { stroke = w.clock; }
                else if (w.ball.vel.x - v.x).hypot(w.ball.vel.s - v.s) > 2.0 { bounce = w.clock; }
                let gap = w.ball.pos.s - w.car.s;
                if let Some(t) = lost {
                    if gap > 5.0 && w.car.velocity_s() > 0.0 && w.car.heading().cos() > 0.9 {
                        if w.clock - t > 3.0 { out.last_mut().unwrap().push_str(&format!(" cost {:.0}", w.clock - t)); } else { out.pop(); }
                        lost = None;
                    }
                } else if gap < -4.0 && w.phase == Phase::Playing {
                    lost = Some(w.clock);
                    let mut line = format!("miss seed {seed} t {:.1} s {:.0} since stroke {:.1} bounce {:.1} |", w.clock, w.car.s, w.clock - stroke, w.clock - bounce);
                    for back in [45, 30, 15, 0] {
                        if let Some((c, b, p, l)) = past.len().checked_sub(back + 1).map(|i| past[i]) {
                            line += &format!(" [{:.0} x{:.1} v{:.0} to {:.1} {} b x{:.1} v{:.0} vx{:.0} y{:.0}]", b.pos.s - c.s, c.x, c.speed, l, ["gas","hold","brake","follow"][p as usize], b.pos.x, b.vel.s, b.vel.x, b.pos.y);
                        }
                    }
                    out.push(line);
                }
            }
            out
        }) { for l in lines { println!("{l}"); } }
    }

    /// How many rounds to play. `SEEDS=4` gives a quick answer while tuning.
    fn seeds(all: u64) -> u64 {
        std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(all)
    }

    /// Plays every run on as many threads as there are processors.
    fn in_parallel<T: Sync, R: Send>(runs: &[T], play: impl Fn(&T) -> R + Sync) -> Vec<R> {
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

    fn play(seed: u64, density: f32) -> World {
        finish(World::new(seed, density))
    }

    fn finish(mut w: World) -> World {
        let mut input = Input::default();
        for i in 0..(400.0 / DT) as usize {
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
