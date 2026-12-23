//! How a car gets from where it is to where it wants to stand: a search over places and headings, by
//! short pieces forward and back, each as tight as the car can turn or less. That gets it round walls
//! and out of corners. And how it then drives along what was found.

use std::{cmp::Reverse, collections::BinaryHeap, f32::consts::TAU, sync::OnceLock};

use sim::{BALL_RADIUS, Body, Car, CarKind, Input, Road, Weather, World, TICK_RATE, putt::{CUP_RADIUS, Spot}, wrap};

use super::lay::{Lay, flood};

/// How many ways it can point, in the search.
const TURNS: usize = 24;
/// The size of a place in the search, and the length of a piece.
const CELL: f32 = 1.0;
const PIECE: f32 = 1.5;
/// Looks at so many places before it gives up.
const MOST: usize = 12_000;
/// Meters that changing between forward and back counts for.
const SWITCH: f32 = 5.0;
/// What a slope of one up for each one along pulls with, m/s^2. If this is a little wrong, it drives up a little
/// slower or faster than it wanted to.
const HILL: f32 = 14.0;

/// What a bot has to know about its car. Tried out, so that it is right whatever the car becomes.
#[derive(Clone, Copy)]
pub struct Shape {
    pub half_width: f32,
    pub half_length: f32,
    pub height: f32,
    pub grip: f32,
    /// One over the radius of its tightest turn, and the distance between its axles.
    tight: f32,
    base: f32,
    /// How fast it gets going, m/s^2, without boost and with it.
    pull: (f32, f32),
}

impl Shape {
    pub fn of(kind: CarKind) -> Self {
        static ALL: [OnceLock<Shape>; CarKind::EVERY.len()] = [const { OnceLock::new() }; CarKind::EVERY.len()];
        *ALL[kind.index() as usize].get_or_init(|| {
            let mut fresh = World::new(1, 50.0).with_road(Road::PuttPalace).with_car(kind);
            while fresh.phase != sim::Phase::Playing {
                fresh.step(Input::default(), &mut Vec::new());
            }
            let pull = [false, true].map(|boost| {
                let mut w = fresh.clone();
                (w.car.x, w.car.s, w.boost) = (5.0, 10.0, 1.0);
                for _ in 0..TICK_RATE * 5 / 4 {
                    w.step(Input { throttle: 1.0, boost, ..Input::default() }, &mut Vec::new());
                }
                w.car.speed / 1.25
            });
            let mut w = fresh;
            (w.car.x, w.car.s) = (0.0, 40.0);
            for _ in 0..360 {
                w.car.x = 0.0;
                w.step(Input { steer: 1.0, throttle: ((3.0 - w.car.speed) * 0.5).clamp(0.0, 1.0), ..Input::default() }, &mut Vec::new());
            }
            // Not from `spin`: at a crawl long cars turn faster than that, with the back wheels too.
            let before = w.car.heading();
            w.step(Input { steer: 1.0, throttle: 0.2, ..Input::default() }, &mut Vec::new());
            let tight = (wrap(w.car.heading() - before) / sim::DT / w.car.speed.max(1.0)).max(0.05);
            let spec = kind.spec();
            Self {
                half_width: spec.half_width,
                half_length: spec.half_length,
                height: spec.height,
                grip: spec.grip,
                tight,
                base: w.car.steered.tan() / tight,
                pull: pull.into(),
            }
        })
    }

    /// How far it takes to get this fast.
    pub fn run_up(&self, speed: f32, boost: bool) -> f32 {
        let pull = if boost { self.pull.1 } else { self.pull.0 };
        speed * speed / (1.6 * pull.max(1.0))
    }

    /// The middles of three circles that cover the car, and how big they are.
    fn circles(&self, x: f32, s: f32, heading: f32) -> ([Spot; 3], f32) {
        let ((sin, cos), end) = (heading.sin_cos(), self.half_length - self.half_width);
        ([(x, s), (x + sin * end, s + cos * end), (x - sin * end, s - cos * end)], self.half_width + 0.12)
    }

    /// Room to spare all round the car.
    pub fn spare(&self, lay: &Lay, x: f32, s: f32, heading: f32) -> f32 {
        let (spots, size) = self.circles(x, s, heading);
        let low = |p: &Spot| {
            let roof = lay.hole.roofs.iter().any(|r| self.height > r.under - 0.1 && r.area.has(p.0, p.1));
            if roof { -1.0 } else { lay.room(p.0, p.1) - size }
        };
        // With its middle over the cup it would fall in.
        let cup = (x - lay.hole.cup.0).hypot(s - lay.hole.cup.1) - CUP_RADIUS - 0.4;
        let falls = self.half_width.hypot(self.half_length) < CUP_RADIUS;
        spots.iter().map(low).fold(if falls { cup } else { f32::MAX }, f32::min)
    }

    /// From the bodywork to the middle of a ball.
    pub fn from_ball(&self, x: f32, s: f32, heading: f32, ball: Spot) -> f32 {
        let (sin, cos) = heading.sin_cos();
        let (dx, ds) = (ball.0 - x, ball.1 - s);
        let (right, ahead) = ((dx * cos - ds * sin).abs(), (dx * sin + ds * cos).abs());
        (right - self.half_width).max(0.0).hypot((ahead - self.half_length).max(0.0))
    }

    /// From the bodywork to that of another car, about.
    pub fn from_car(&self, x: f32, s: f32, heading: f32, other: &Body) -> f32 {
        let (sin, cos) = other.yaw.sin_cos();
        let (spots, size) = self.circles(x, s, heading);
        let away = |p: &Spot| {
            let (dx, ds) = (p.0 - other.x, p.1 - other.s);
            let (right, ahead) = ((dx * cos - ds * sin).abs(), (dx * sin + ds * cos).abs());
            (right - other.half_width).max(0.0).hypot((ahead - other.half_length).max(0.0)) - size
        };
        spots.iter().map(away).fold(f32::MAX, f32::min)
    }
}

/// Where a way should end: on the line through this place with this heading, so far behind it or a bit more.
#[derive(Clone, Copy, Debug)]
pub struct Goal {
    pub x: f32,
    pub s: f32,
    pub heading: f32,
    pub near: f32,
    pub far: f32,
}

impl Goal {
    /// Behind it, to the right of the line, and turned off it.
    fn off(&self, x: f32, s: f32, turned: f32) -> (f32, f32, f32) {
        let ((sin, cos), (dx, ds)) = (self.heading.sin_cos(), (x - self.x, s - self.s));
        (-(dx * sin + ds * cos), dx * cos - ds * sin, wrap(turned - self.heading))
    }

    fn reached(&self, x: f32, s: f32, turned: f32) -> bool {
        let (behind, aside, off) = self.off(x, s, turned);
        (self.near..=self.far).contains(&behind) && aside.abs() < 0.2 && off.abs() < 0.1
    }

    /// Whether this car stands right where it wants to be.
    pub fn is_taken(&self, shape: &Shape, by: &Body) -> bool {
        let (sin, cos) = self.heading.sin_cos();
        let at = |b: f32| shape.from_car(self.x - sin * b, self.s - cos * b, self.heading, by) < 0.1;
        at(self.near) && at((self.near + self.far) / 2.0)
    }
}

#[derive(Clone, Copy)]
pub struct Node {
    x: f32,
    s: f32,
    heading: f32,
    cost: f32,
    from: u32,
    /// How it got here: to the right positive, and whether backwards.
    bend: f32,
    back: bool,
}

/// A place on the way.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub x: f32,
    pub s: f32,
    pub heading: f32,
    bend: f32,
    pub back: bool,
    /// As fast as it may be here.
    most: f32,
}

/// A search that can be spread over many steps.
pub struct Search {
    lay: &'static Lay,
    shape: Shape,
    goal: Goal,
    /// Balls to stay away from, the own one first, and cars that stand in the way.
    balls: Vec<Spot>,
    cars: Vec<Body>,
    wide: usize,
    /// How far it is from each place, for a car that could turn on the spot.
    guess: Vec<f32>,
    pub nodes: Vec<Node>,
    best: Vec<f32>,
    heap: BinaryHeap<Reverse<(u32, u32)>>,
    /// Room that there was at the start, to spare and to ball and cars. It may begin in a tight spot.
    begin: (f32, f32, f32),
}

impl Search {
    pub fn new(lay: &'static Lay, car: &Car, goal: Goal, balls: Vec<Spot>, cars: Vec<Body>) -> Self {
        let shape = Shape::of(car.kind);
        let hole = lay.hole;
        let (wide, long) = (((hole.across.1 - hole.across.0) / CELL) as usize + 2, ((hole.to - hole.from) / CELL) as usize + 2);
        let mut search = Self {
            lay, shape, goal, balls, cars, wide,
            guess: Vec::new(),
            nodes: Vec::new(),
            best: vec![f32::MAX; wide * long * TURNS],
            heap: BinaryHeap::new(),
            begin: (0.0, 0.0, 0.0),
        };
        let place = |i: usize| (hole.across.0 + (i % wide) as f32 * CELL, hole.from + (i / wide) as f32 * CELL);
        let open = |i: usize| {
            let (x, s) = place(i);
            let spare = lay.room(x, s) - shape.half_width;
            (spare > -0.2).then_some(if spare < 0.5 || lay.under_roof(x, s) { 1.5 } else { 1.0 })
        };
        let (Goal { x, s, near, far, .. }, (sin, cos)) = (goal, goal.heading.sin_cos());
        let seeds = (0..=((far - near) / CELL) as usize).map(|i| near + i as f32 * CELL).map(|b| search.cell(x - sin * b, s - cos * b));
        let seeds: Vec<_> = seeds.collect();
        search.guess = flood(wide, long, CELL, &seeds, open);
        let (x, s, heading) = (car.x, car.s, car.heading());
        search.begin = search.gaps(x, s, heading);
        search.nodes.push(Node { x, s, heading, cost: 0.0, from: 0, bend: 0.0, back: car.speed < -0.5 });
        search.heap.push(Reverse((0, 0)));
        search
    }

    fn cell(&self, x: f32, s: f32) -> usize {
        let at = |v: f32| (v / CELL).round().max(0.0) as usize;
        let long = self.best.len() / TURNS / self.wide;
        at(s - self.lay.hole.from).min(long - 1) * self.wide + at(x - self.lay.hole.across.0).min(self.wide - 1)
    }

    /// To walls and pits, to the balls, and to the cars.
    fn gaps(&self, x: f32, s: f32, heading: f32) -> (f32, f32, f32) {
        let ball = self.balls.iter().take(1).map(|b| self.shape.from_ball(x, s, heading, *b) - BALL_RADIUS);
        let car = self.cars.iter().map(|c| self.shape.from_car(x, s, heading, c));
        (self.shape.spare(self.lay, x, s, heading), ball.fold(f32::MAX, f32::min), car.fold(f32::MAX, f32::min))
    }

    /// What being there costs on top, or that it can't be there.
    fn price(&self, x: f32, s: f32, heading: f32) -> Option<f32> {
        let (wall, ball, car) = self.gaps(x, s, heading);
        let enough = |gap: f32, least: f32, begin: f32| gap >= least || gap >= begin - 0.02;
        if !(enough(wall, 0.0, self.begin.0) && enough(ball, 0.2, self.begin.1) && enough(car, 0.25, self.begin.2)) {
            return None;
        }
        let others = self.balls.iter().skip(1).any(|b| self.shape.from_ball(x, s, heading, *b) < BALL_RADIUS + 0.1);
        let roof = self.lay.under_roof(x, s);
        Some((0.5 - wall).clamp(0.0, 1.5) * 1.5 + f32::from(others) * 3.0 + f32::from(roof) * 6.0)
    }

    /// How far it still is, about.
    pub fn rest(&self, n: &Node) -> f32 {
        let turn = wrap(self.goal.heading - n.heading).abs() / self.shape.tight;
        self.guess[self.cell(n.x, n.s)].max(turn)
    }

    /// Goes on for so many places. `None` while there is more to do, and then the way, if there is one.
    pub fn go_on(&mut self, places: usize) -> Option<Option<Vec<Mark>>> {
        for _ in 0..places {
            let Some(Reverse((_, i))) = self.heap.pop() else { return Some(None) };
            let n = self.nodes[i as usize];
            if self.goal.reached(n.x, n.s, n.heading) {
                return Some(Some(self.trace(i)));
            }
            // The pieces hardly ever end just where it should stand, so from close by it steers onto the line.
            if i % 4 == 0 && self.guess[self.cell(n.x, n.s)] < 14.0 {
                for back in [n.back, !n.back] {
                    if let Some(last) = self.join(&n, back) {
                        let mut way = self.trace(i);
                        way.extend(last);
                        return Some(Some(way));
                    }
                }
            }
            if self.nodes.len() > MOST {
                return Some(None);
            }
            for back in [false, true] {
                for bend in [-0.85, -0.4, 0.0, 0.4, 0.85] {
                    let bend = bend * self.shape.tight;
                    let to = |far: f32| moved((n.x, n.s, n.heading), bend, if back { -far } else { far });
                    let ((mx, ms, mh), (x, s, heading)) = (to(PIECE / 2.0), to(PIECE));
                    let (Some(half), Some(end)) = (self.price(mx, ms, mh), self.price(x, s, heading)) else { continue };
                    let mut cost = n.cost + PIECE * if back { 1.5 } else { 1.0 } + half + end;
                    cost += (bend - n.bend).abs() / self.shape.tight * 0.4;
                    if back != n.back {
                        cost += SWITCH;
                    }
                    let turn = (heading.rem_euclid(TAU) / TAU * TURNS as f32) as usize % TURNS;
                    let place = self.cell(x, s) * TURNS + turn;
                    if cost + 0.01 >= self.best[place] {
                        continue;
                    }
                    let next = Node { x, s, heading, cost, from: i, bend, back };
                    let rest = self.rest(&next);
                    if rest == f32::MAX {
                        continue;
                    }
                    self.best[place] = cost;
                    self.heap.push(Reverse(((cost + rest * 1.3).to_bits(), self.nodes.len() as u32)));
                    self.nodes.push(next);
                }
            }
        }
        None
    }

    fn join(&self, n: &Node, back: bool) -> Option<Vec<Mark>> {
        let Goal { near, far, .. } = self.goal;
        let (mut at, mut marks, way) = ((n.x, n.s, n.heading), Vec::new(), if back { -1.0 } else { 1.0 });
        for _ in 0..40 {
            if self.goal.reached(at.0, at.1, at.2) {
                return Some(marks);
            }
            let (behind, aside, off) = self.goal.off(at.0, at.1, at.2);
            if back && behind > far || !back && behind < near || off.abs() > 1.6 {
                return None;
            }
            let bend = (-aside * 0.3 - off * 0.95 * way).clamp(-0.85 * self.shape.tight, 0.85 * self.shape.tight);
            at = moved(at, bend, way * PIECE / 3.0);
            self.price(at.0, at.1, at.2)?;
            marks.push(Mark { x: at.0, s: at.1, heading: at.2, bend, back, most: 0.0 });
        }
        None
    }

    fn trace(&self, mut i: u32) -> Vec<Mark> {
        let mut pieces = Vec::new();
        while i > 0 {
            pieces.push(self.nodes[i as usize]);
            i = self.nodes[i as usize].from;
        }
        let mut marks = Vec::new();
        for n in pieces.iter().rev() {
            let from = self.nodes[n.from as usize];
            for part in 1..=3 {
                let far = PIECE * part as f32 / 3.0 * if n.back { -1.0 } else { 1.0 };
                let (x, s, heading) = moved((from.x, from.s, from.heading), n.bend, far);
                marks.push(Mark { x, s, heading, bend: n.bend, back: n.back, most: 0.0 });
            }
        }
        marks
    }
}

/// Along a circle, or straight on.
fn moved((x, s, heading): (f32, f32, f32), bend: f32, far: f32) -> (f32, f32, f32) {
    let middle = heading + bend * far / 2.0;
    (x + middle.sin() * far, s + middle.cos() * far, wrap(heading + bend * far))
}

/// Says how fast to go everywhere: slowly into bends, and to a stop where it changes direction.
pub fn pace(marks: &mut [Mark], shape: &Shape, cruise: f32) {
    let mut most = 0.8;
    for i in (0..marks.len()).rev() {
        let ends = marks.get(i + 1).is_none_or(|n| n.back != marks[i].back);
        let (m, far) = (&mut marks[i], PIECE / 3.0);
        let top = if m.back { cruise * 0.6 } else { cruise };
        let bend = (0.35 * shape.grip / m.bend.abs().max(0.001)).sqrt();
        most = if ends { 0.8 } else { (most * most + 2.0 * 4.5 * far).sqrt() }.min(top).min(bend);
        m.most = most;
    }
}

/// Drives along a way. `at` is how far it has come, and `most` the speed it may have. Gives what to do,
/// or nothing once it is there.
pub fn follow(marks: &[Mark], at: &mut usize, car: &Car, shape: &Shape, most: f32, w: &World) -> Option<Input> {
    let behind = |m: &Mark| {
        let (sin, cos) = m.heading.sin_cos();
        ((car.x - m.x) * sin + (car.s - m.s) * cos) * if m.back { -1.0 } else { 1.0 }
    };
    while let Some(m) = marks.get(*at) {
        let ends = marks.get(*at + 1).is_none_or(|n| n.back != m.back);
        // The last one before it turns round has to be reached at a crawl.
        if behind(m) < if ends { -0.15 } else { 0.0 } || ends && car.speed.abs() > 1.5 {
            break;
        }
        *at += 1;
    }
    let m = marks.get(*at)?;
    let speed = m.most.min(most);
    let (sin, cos) = m.heading.sin_cos();
    // Seen from the mark, back along its bend to where the car is.
    let ahead = -behind(m);
    let aside = (car.x - m.x) * cos - (car.s - m.s) * sin - m.bend * ahead * ahead / 2.0;
    let way = if m.back { -1.0 } else { 1.0 };
    let off = wrap(car.heading() - m.heading + m.bend * ahead * way);
    let bend = m.bend - aside * 0.3 - off * 0.9 * way;
    Some(pedals(car, speed * way, steer(car, shape, bend, w.weather), climb(w, shape)))
}

/// The wheel for a bend, whatever the speed.
pub fn steer(car: &Car, shape: &Shape, bend: f32, weather: Weather) -> f32 {
    let most = 0.7 * shape.grip / (car.speed * car.speed).max(1.0);
    let angle = (bend.clamp(-most, most) * shape.base).atan();
    car.steer_to(angle, &Input::default(), weather)
}

/// Share of the gas that it takes to stand still on the hill it is on, below zero downhill.
pub fn climb(w: &World, shape: &Shape) -> f32 {
    let Some(round) = &w.putt else { return 0.0 };
    let ((sin, cos), (across, along)) = (w.car.heading().sin_cos(), round.map().slope(w.car.x, w.car.s));
    (across * sin + along * cos) * HILL / shape.pull.0
}

/// Gas and brake for a speed, below zero for backwards. `climb` is for the hill.
pub fn pedals(car: &Car, want: f32, steer: f32, climb: f32) -> Input {
    let speed = car.speed * car.drift.cos();
    let mut input = Input { steer, ..Input::default() };
    if want.abs() < 0.05 {
        if speed.abs() < 0.7 {
            input.handbrake = true;
        } else if speed > 0.0 {
            input.brake = (speed * 0.4).clamp(0.3, 1.0);
        } else {
            input.throttle = 0.6;
        }
    } else if want > 0.0 {
        if speed < want {
            input.throttle = ((want - speed) * 0.6 + climb).clamp(0.13, 1.0);
        } else if speed > want + 0.4 {
            input.brake = ((speed - want) * 0.4).min(1.0);
        }
    } else if speed > want {
        input.brake = ((speed - want) * 0.6 - climb).clamp(0.13, 1.0);
    } else if speed < want - 0.4 && speed < -1.0 {
        input.throttle = ((want - speed) * 0.4).min(1.0);
    }
    input
}
