//! Which way to hit the ball, and how hard. The bot rolls it ahead for a few hundred shots, from walls and
//! over ramps as it may come, and takes the one that leaves the fewest strokes even if it isn't hit well.
//! What a hit does to the ball it asks the rules, so nothing here has to change with them.

use std::f32::consts::TAU;

use sim::{BALL_RADIUS, Ball, BallEvent, Body, Car, CarKind, DT, Road, Vec3, World, putt::Spot, upcoming_hit, wrap};

use super::{dice::Dice, lay::Lay, way::{Goal, Shape}};

/// Steps of the rules to one of looking ahead, and the most seconds of that.
const COARSE: u32 = 4;
/// The same for a first look.
const ROUGH: u32 = 8;
const LONGEST: f32 = 14.0;
/// How fast the car may be when it hits, m/s.
const SPEEDS: [f32; 9] = [1.2, 2.0, 3.0, 4.4, 6.0, 8.0, 10.5, 13.0, 15.5];
/// The best this many of a first look get a second one.
const PICKED: usize = 6;
/// Strokes that a hit costs that makes the ball come back into the car, or run into something that nobody
/// can tell where it sends it: another ball, or a car.
const COMES_BACK: f32 = 0.3;
const RUNS_INTO: f32 = 0.6;

/// Where to hit the ball from.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    /// Where the ball lies.
    pub ball: Spot,
    /// Which way the car points, how fast it goes, and how far to its right the ball is.
    pub heading: f32,
    pub speed: f32,
    pub offset: f32,
    /// Where there is too little room without.
    pub boost: bool,
    /// Strokes from here to the cup, this one included.
    pub worth: f32,
}

impl Shot {
    /// The middle of the car when it touches the ball, or so far before.
    pub fn stand(&self, shape: &Shape, before: f32) -> Spot {
        let ((sin, cos), back) = (self.heading.sin_cos(), shape.half_length + BALL_RADIUS + before);
        (self.ball.0 - cos * self.offset - sin * back, self.ball.1 + sin * self.offset - cos * back)
    }

    /// Room it takes to get this fast and be straight by then.
    pub fn run_up(&self, shape: &Shape) -> f32 {
        1.2 + shape.run_up(self.speed, self.boost)
    }

    pub fn goal(&self, lay: &Lay, shape: &Shape, bodies: &[Body]) -> Goal {
        let (x, s) = self.stand(shape, 0.0);
        let least = self.run_up(shape);
        let far = free(lay, shape, self, least + 7.0, bodies);
        Goal { x, s, heading: self.heading, near: least.min(far - 0.5).max(0.4), far: far.max(1.0) }
    }

    /// Off by so much, for whoever does not hit it as they meant to.
    pub fn off(&self, aim: f32, speed: f32) -> Self {
        Self { heading: wrap(self.heading + aim), speed: self.speed * speed, ..*self }
    }
}

/// How far the car can stand back behind the ball, up to `most`. Below zero if it can't even touch it.
fn free(lay: &Lay, shape: &Shape, shot: &Shot, most: f32, bodies: &[Body]) -> f32 {
    let mut far = 0.0;
    while far <= most {
        let (x, s) = shot.stand(shape, far);
        if shape.spare(lay, x, s, shot.heading) < 0.0 || bodies.iter().any(|b| shape.from_car(x, s, shot.heading, b) < 0.15) {
            return far - 0.5;
        }
        far += 0.5;
    }
    most
}

/// How the ball leaves a car of this kind, across and along the way that it points.
pub fn struck(kind: CarKind, speed: f32, offset: f32) -> Spot {
    let ball = Ball { teed: false, ..Ball::resting_at(offset, 40.0) };
    let s = ball.pos.s - kind.spec().half_length - BALL_RADIUS - 0.03;
    let mut car = Car::new(kind);
    (car.x, car.s, car.speed) = (0.0, s, speed);
    let after = upcoming_hit(&car, &ball, Road::PuttPalace, false, 1.0);
    after.map_or((0.0, 0.0), |b| (b.vel.x, b.vel.s))
}

/// Strokes that it takes from a place where the ball lies, by looking at it.
fn left_from(lay: &Lay, shape: &Shape, x: f32, s: f32) -> f32 {
    let (far, cup) = (lay.to_go(x, s), lay.hole.cup);
    let straight = lay.sees((x, s), cup);
    let mut left = if straight { 1.05 + (far / 70.0).min(0.7) } else { 1.9 + far / 90.0 };
    if lay.to_wall(x, s) < BALL_RADIUS + 0.5 {
        left += 0.2;
    }
    if straight && far > 1.0 {
        // About as fast as the ball has to be to get there, and up there, and the car for that.
        let up = (lay.hole.floor(cup.0, cup.1) - lay.hole.floor(x, s)).max(0.0);
        let speed = (6.0 * far + 28.0 * up).sqrt() / 2.2;
        let heading = (cup.0 - x).atan2(cup.1 - s);
        let shot = Shot { ball: (x, s), heading, speed, offset: 0.0, boost: speed > 6.0, worth: 0.0 };
        let need = shot.run_up(shape).min(16.0);
        left += (1.0 - free(lay, shape, &shot, need, &[]) / need).max(0.0);
    }
    if lay.under_roof(x, s) {
        left += 5.0;
    }
    left
}

/// A ball on its way, looked at a bit at a time.
pub struct Roll {
    ball: Ball,
    from: Vec3,
    /// How long after the hole began, if what moves should be there.
    ticks: Option<u32>,
    /// Where the car stands and which way it goes, for balls that come back.
    car: Option<(Spot, f32)>,
    /// Steps of the rules at once.
    pace: u32,
    /// Bounces off walls that can still be foreseen.
    sees: u32,
    done: u32,
    still: u32,
}

impl Roll {
    pub fn new(ball: Ball, ticks: Option<u32>, car: Option<(Spot, f32)>) -> Self {
        Self { ball, from: ball.pos, ticks, car, pace: COARSE, sees: u32::MAX, done: 0, still: 0 }
    }

    /// Goes on until it is over or `steps` are used up. Then says how many strokes are left from where the
    /// ball ends: none if it went in.
    pub fn go_on(&mut self, lay: &Lay, shape: &Shape, clutter: &Clutter, steps: &mut u32) -> Option<f32> {
        let dt = DT * self.pace as f32;
        while *steps > 0 {
            *steps -= 1;
            let ball = &mut self.ball;
            let event = lay.hole.roll(ball, self.ticks.map(|t| t + self.done * self.pace), dt);
            self.done += 1;
            let (x, s) = (ball.pos.x, ball.pos.s);
            match event {
                BallEvent::Holed => return Some(0.0),
                BallEvent::Barrier if self.sees == 0 => return Some(left_from(lay, shape, x, s) + 0.4),
                BallEvent::Barrier => self.sees -= 1,
                BallEvent::Lost => return Some(left_from(lay, shape, self.from.x, self.from.s) + 0.3),
                _ => {}
            }
            // On a slope it may only be turning round.
            self.still = if ball.vel.x.abs() + ball.vel.s.abs() < 0.12 { self.still + 1 } else { 0 };
            if self.still * self.pace > 32 {
                return Some(left_from(lay, shape, x, s));
            }
            if clutter.meets(x, s) {
                return Some(left_from(lay, shape, x, s) + RUNS_INTO);
            }
            if let Some((car, heading)) = self.car
                && self.done * self.pace > 72
            {
                let ((sin, cos), (dx, ds)) = (heading.sin_cos(), (x - car.0, s - car.1));
                if (dx * cos - ds * sin).abs() < 2.0 && (-2.5..5.0).contains(&(dx * sin + ds * cos)) {
                    return Some(left_from(lay, shape, x, s) + COMES_BACK);
                }
            }
            if self.done as f32 * dt > LONGEST {
                return Some(left_from(lay, shape, x, s) + 0.5);
            }
        }
        None
    }
}

/// What lies and stands about: the balls of others, and cars and people.
#[derive(Clone, Default)]
pub struct Clutter {
    pub balls: Vec<Spot>,
    pub bodies: Vec<Body>,
}

impl Clutter {
    fn meets(&self, x: f32, s: f32) -> bool {
        let close = |b: &Body| {
            let ((sin, cos), (dx, ds)) = (b.yaw.sin_cos(), (x - b.x, s - b.s));
            let (right, ahead) = ((dx * cos - ds * sin).abs(), (dx * sin + ds * cos).abs());
            (right - b.half_width).max(0.0).hypot((ahead - b.half_length).max(0.0)) < BALL_RADIUS
        };
        self.balls.iter().any(|b| (b.0 - x).hypot(b.1 - s) < 2.0 * BALL_RADIUS) || self.bodies.iter().any(close)
    }
}

/// How well somebody plays, as far as planning goes.
#[derive(Clone, Copy)]
pub struct Eye {
    /// How far off their hits usually are: radians, and share of the speed.
    pub aim: f32,
    pub force: f32,
    /// How many bounces they can see coming.
    pub sees: u32,
    /// Strokes that they misjudge a shot by.
    pub blur: f32,
}

/// Thinks about a shot, a little at a time.
pub struct Planner {
    lay: &'static Lay,
    kind: CarKind,
    shape: Shape,
    pub ball: Vec3,
    eye: Eye,
    clutter: Clutter,
    /// Where the car is now, as shorter ways are better, and whether it has boost left.
    from: Spot,
    boost: bool,
    /// Which ways to look at yet, which shots, and what came out.
    headings: Vec<f32>,
    todo: Vec<Shot>,
    seen: Vec<Shot>,
    /// The one it is at: how often it was rolled, what came out together, and the ball on its way.
    now: Option<(Shot, usize, f32, Roll)>,
    /// How often the best were looked at more closely.
    round: usize,
    dice: Dice,
}

impl Planner {
    pub fn new(lay: &'static Lay, w: &World, ball: Vec3, eye: Eye, clutter: Clutter, mut dice: Dice) -> Self {
        let (kind, from, boost) = (w.car.kind, (w.car.x, w.car.s), w.boost > 0.2);
        let here = (ball.x, ball.s);
        let to = |p: Spot| (p.0 - here.0).atan2(p.1 - here.1);
        let mut headings: Vec<f32> = (0..36).map(|i| (i as f32 + dice.share()) / 36.0 * TAU).collect();
        // The cup, what the way round passes, and right beside them.
        let cup = to(lay.hole.cup);
        headings.extend([-0.06, -0.03, 0.0, 0.03, 0.06].map(|a| cup + a));
        headings.extend(lay.hole.route.iter().filter(|r| (r.0 - here.0).hypot(r.1 - here.1) > 6.0).map(|r| to(*r)));
        Self {
            lay, kind, shape: Shape::of(kind), ball, eye, clutter, from, boost, headings, dice,
            todo: Vec::new(), seen: Vec::new(), now: None, round: 0,
        }
    }

    /// All speeds that there is room for, that way.
    fn consider(&mut self, heading: f32) {
        // Beside a wall the car can't get right behind it.
        for offset in [0.0, 0.3, -0.3, 0.6, -0.6] {
            let shot = Shot { ball: (self.ball.x, self.ball.s), heading: wrap(heading), speed: 0.0, offset, boost: false, worth: f32::MAX };
            let room = free(self.lay, &self.shape, &shot, 32.0, &self.clutter.bodies);
            if room < 1.5 {
                continue;
            }
            let ways = if self.boost { &[false, true][..] } else { &[false] };
            let speeds = SPEEDS.into_iter().filter_map(|speed| {
                ways.iter().map(|&boost| Shot { speed, boost, ..shot }).find(|s| s.run_up(&self.shape) <= room)
            });
            self.todo.extend(speeds);
            return;
        }
    }

    /// The ball right after this hit.
    fn hit(&self, shot: &Shot) -> Ball {
        let ((across, along), (sin, cos)) = (struck(self.kind, shot.speed, shot.offset), shot.heading.sin_cos());
        let vel = Vec3 { x: across * cos + along * sin, y: 0.0, s: along * cos - across * sin };
        Ball { pos: self.ball, vel, ..Ball::default() }
    }

    /// The ball for a shot that is a little off, the first time not at all.
    fn begin(&self, shot: &Shot, nth: usize) -> Roll {
        let (a, f) = (self.eye.aim * 1.2, self.eye.force * 1.2);
        let (aim, speed) = [(0.0, 1.0), (a, 1.0), (-a, 1.0), (0.0, 1.0 + f), (0.0, 1.0 - f)][nth];
        let shot = shot.off(aim, speed);
        let pace = if self.round == 0 { ROUGH } else { COARSE };
        Roll { pace, sees: self.eye.sees, ..Roll::new(self.hit(&shot), None, Some((shot.stand(&self.shape, 0.0), shot.heading))) }
    }

    /// Thinks for so many steps of a ball. True once it knows enough.
    pub fn think(&mut self, mut steps: u32) -> bool {
        while steps > 0 {
            if let Some((shot, nth, sum, roll)) = &mut self.now {
                let Some(left) = roll.go_on(self.lay, &self.shape, &self.clutter, &mut steps) else { return false };
                // A ball that rolls for long takes time as well.
                let left = left + roll.done as f32 * roll.pace as f32 * DT * 0.03;
                let (mut shot, nth, sum) = (*shot, *nth + 1, *sum + left);
                // At first one look is enough, and then it counts what can go wrong.
                let times = if self.round == 0 { 1 } else { 5 };
                if nth < times {
                    self.now = Some((shot, nth, sum, self.begin(&shot, nth)));
                    continue;
                }
                // A long way round takes time.
                let stand = shot.stand(&self.shape, shot.run_up(&self.shape));
                shot.worth = 1.0 + sum / times as f32 + (stand.0 - self.from.0).hypot(stand.1 - self.from.1) / 150.0;
                shot.worth += self.dice.around() * self.eye.blur;
                self.seen.push(shot);
                self.now = None;
            } else if let Some(shot) = self.todo.pop() {
                self.now = Some((shot, 0, 0.0, self.begin(&shot, 0)));
            } else if let Some(heading) = self.headings.pop() {
                self.consider(heading);
                steps = steps.saturating_sub(20);
            } else if self.next_round() {
                return true;
            }
        }
        false
    }

    /// Picks what to look at more closely. True when that has been done often enough.
    fn next_round(&mut self) -> bool {
        let best = self.best();
        self.round += 1;
        let (turn, press) = match self.round {
            1 => {
                self.todo = best;
                self.seen.clear();
                return self.todo.is_empty();
            }
            2 => (0.05, 0.12),
            3 => (0.02, 0.05),
            _ => return true,
        };
        for shot in best.iter().take(2) {
            self.todo.extend([(turn, 1.0), (-turn, 1.0), (0.0, 1.0 + press), (0.0, 1.0 - press)].map(|(a, f)| shot.off(a, f)));
        }
        let (shape, bodies) = (self.shape, &self.clutter.bodies);
        self.todo.retain(|s| free(self.lay, &shape, s, 32.0, bodies) >= s.run_up(&shape).min(31.0));
        false
    }

    /// The best ones that differ, the first the best.
    pub fn best(&mut self) -> Vec<Shot> {
        self.seen.sort_by(|a, b| a.worth.total_cmp(&b.worth));
        let mut best: Vec<Shot> = Vec::new();
        for s in &self.seen {
            let like = |b: &Shot| wrap(b.heading - s.heading).abs() < 0.08 && (b.speed / s.speed - 1.0).abs() < 0.2;
            if best.len() < PICKED && !best.iter().any(like) {
                best.push(*s);
            }
        }
        best
    }
}
