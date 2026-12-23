//! What a bot knows of a hole by heart: how much room there is at every place, and how far the ball
//! has to go from there. Worked out once from the drawing in `sim::putt`, and shared by all bots.

use std::{cmp::Reverse, collections::BinaryHeap, sync::OnceLock};

use sim::{BALL_RADIUS, putt::{self, Hole, Spot, WALL_HALF}};

/// Meters from one place to the next.
const CELL: f32 = 0.5;
/// Nobody drives over a step higher than this.
const STEP: f32 = 0.3;

pub struct Lay {
    pub hole: &'static Hole,
    wide: usize,
    long: usize,
    /// Meters to the nearest wall, pit or step, and only to the nearest wall.
    room: Vec<f32>,
    walls: Vec<f32>,
    /// Meters for the ball round all walls and pits to the cup.
    to_go: Vec<f32>,
}

pub fn lay(number: usize) -> &'static Lay {
    static ALL: [OnceLock<Lay>; putt::HOLES] = [const { OnceLock::new() }; putt::HOLES];
    ALL[number].get_or_init(|| Lay::new(&putt::holes()[number]))
}

fn from_line(a: Spot, b: Spot, x: f32, s: f32) -> f32 {
    let (dx, ds) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (s - a.1) * ds) / (dx * dx + ds * ds).max(1e-6)).clamp(0.0, 1.0);
    (x - a.0 - dx * t).hypot(s - a.1 - ds * t)
}

/// The shortest way from the seeds to every place, by steps to its eight neighbors, where `open` says how
/// much longer than usual a meter is there, or that there is no way. `cell` is the size of a step.
pub fn flood(wide: usize, long: usize, cell: f32, seeds: &[usize], open: impl Fn(usize) -> Option<f32>) -> Vec<f32> {
    let mut far = vec![f32::MAX; wide * long];
    let mut heap = BinaryHeap::new();
    for &i in seeds {
        far[i] = 0.0;
        heap.push(Reverse((0u32, i)));
    }
    while let Some(Reverse((bits, i))) = heap.pop() {
        let so_far = f32::from_bits(bits);
        if so_far > far[i] {
            continue;
        }
        let (x, s) = ((i % wide) as i32, (i / wide) as i32);
        for (dx, ds) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (nx, ns) = (x + dx, s + ds);
            if nx < 0 || ns < 0 || nx >= wide as i32 || ns >= long as i32 {
                continue;
            }
            let n = ns as usize * wide + nx as usize;
            let Some(times) = open(n) else { continue };
            let there = so_far + cell * times * if dx * ds == 0 { 1.0 } else { std::f32::consts::SQRT_2 };
            // Positive numbers have the same order as their bits.
            if there < far[n] {
                far[n] = there;
                heap.push(Reverse((there.to_bits(), n)));
            }
        }
    }
    far
}

impl Lay {
    fn new(hole: &'static Hole) -> Self {
        let wide = ((hole.across.1 - hole.across.0) / CELL) as usize + 2;
        let long = ((hole.to - hole.from) / CELL) as usize + 2;
        let place = |i: usize| (hole.across.0 + (i % wide) as f32 * CELL, hole.from + (i / wide) as f32 * CELL);
        // Steps, found by looking how high the neighbors are.
        let mut steps = Vec::new();
        for i in 0..wide * long {
            let (x, s) = place(i);
            for (dx, ds) in [(CELL, 0.0), (0.0, CELL)] {
                let on = hole.inside(x, s) && hole.inside(x + dx, s + ds);
                if on && (hole.floor(x, s) - hole.floor(x + dx, s + ds)).abs() > STEP {
                    steps.push((x + dx / 2.0, s + ds / 2.0));
                }
            }
        }
        let mut lay = Self { hole, wide, long, room: Vec::new(), walls: Vec::new(), to_go: Vec::new() };
        for i in 0..wide * long {
            let (x, s) = place(i);
            let wall = if hole.inside(x, s) {
                hole.walls.iter().map(|w| from_line(w.a, w.b, x, s) - WALL_HALF).fold(f32::MAX, f32::min)
            } else {
                -1.0
            };
            let pit = |p: &putt::Area| (p.x.0 - x).max(x - p.x.1).max(0.0).hypot((p.s.0 - s).max(s - p.s.1).max(0.0));
            let pits = hole.pits.iter().map(pit).fold(f32::MAX, f32::min);
            lay.walls.push(wall);
            lay.room.push(wall.min(pits));
        }
        // Further away than this, nobody asks how far a step is.
        let near = (4.0 / CELL) as usize;
        for (x, s) in steps {
            let at = lay.cell(x, s);
            for row in (at / wide).saturating_sub(near)..(at / wide + near).min(long) {
                for i in row * wide + (at % wide).saturating_sub(near)..row * wide + (at % wide + near).min(wide) {
                    let p = place(i);
                    lay.room[i] = lay.room[i].min((p.0 - x).hypot(p.1 - s));
                }
            }
        }
        let cup = lay.cell(hole.cup.0, hole.cup.1);
        let open = |i: usize| {
            let (x, s) = place(i);
            (lay.walls[i] > BALL_RADIUS * 0.8 && !hole.pits.iter().any(|p| p.has(x, s))).then_some(1.0)
        };
        lay.to_go = flood(wide, long, CELL, &[cup], open);
        lay
    }

    fn cell(&self, x: f32, s: f32) -> usize {
        let at = |v: f32, low: f32, most: usize| (((v - low) / CELL).round().max(0.0) as usize).min(most - 1);
        at(s, self.hole.from, self.long) * self.wide + at(x, self.hole.across.0, self.wide)
    }

    fn between(&self, of: &[f32], x: f32, s: f32) -> f32 {
        let (u, v) = ((x - self.hole.across.0) / CELL, (s - self.hole.from) / CELL);
        if u < 0.0 || v < 0.0 || u >= (self.wide - 1) as f32 || v >= (self.long - 1) as f32 {
            return -1.0;
        }
        let (i, p, q) = (v as usize * self.wide + u as usize, u.fract(), v.fract());
        (of[i] * (1.0 - p) + of[i + 1] * p) * (1.0 - q) + (of[i + self.wide] * (1.0 - p) + of[i + self.wide + 1] * p) * q
    }

    /// Meters to anything a car can't drive over. Below zero outside.
    pub fn room(&self, x: f32, s: f32) -> f32 {
        self.between(&self.room, x, s)
    }

    pub fn to_wall(&self, x: f32, s: f32) -> f32 {
        self.between(&self.walls, x, s)
    }

    /// Meters for the ball from here to the cup, round everything.
    pub fn to_go(&self, x: f32, s: f32) -> f32 {
        self.to_go[self.cell(x, s)].min(300.0)
    }

    /// Whether nothing that stands still is in the way of a ball from here straight to there.
    pub fn sees(&self, from: Spot, to: Spot) -> bool {
        let far = (to.0 - from.0).hypot(to.1 - from.1);
        (1..far as usize).all(|i| {
            let t = i as f32 / far;
            let (x, s) = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            self.to_wall(x, s) > BALL_RADIUS * 0.9 && !self.hole.pits.iter().any(|p| p.has(x, s))
        })
    }

    pub fn under_roof(&self, x: f32, s: f32) -> bool {
        self.hole.roofs.iter().any(|r| r.area.has(x, s))
    }
}
