//! Tug of War: how hard everybody pushes, and where that got the ball. See `sim::tug`.

use serde::{Deserialize, Serialize};
use sim::{PLAYERS, tug::{Ending, Game, Giant, Hand, Stand}};

/// What a player's car does to the ball, at the step of the `State` it comes with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Effort {
    /// Everything since the kick-off, in tens of kg m/s: to the right and down the road.
    pub sum: (i32, i32),
    /// What the engine wants to give it right now, in tenths of a kN.
    pub lean: (i16, i16),
    /// So that nothing old counts for a new ball.
    pub kickoff: u8,
}

impl Effort {
    pub fn of(effort: &sim::tug::Effort) -> Self {
        let (sum, lean) = (effort.sum, effort.lean);
        let small = |v: f32| (v * 10.0).round() as i16;
        Self { sum: (tens(sum.0), tens(sum.1)), lean: (small(lean.0), small(lean.1)), kickoff: effort.kickoff }
    }

    pub fn at(&self, tick: u32) -> sim::tug::Effort {
        let lean = (f32::from(self.lean.0) / 10.0, f32::from(self.lean.1) / 10.0);
        sim::tug::Effort { tick, sum: tonnes(self.sum), lean, kickoff: self.kickoff }
    }
}

/// Where the ball is at one step, and what is in that already.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tug {
    pub tick: u32,
    /// Centimeters across and along the road, and cm/s.
    pub place: (i16, i32),
    pub speed: (i16, i16),
    /// By place on the grid: how much of everybody's sum, in the same units.
    pub applied: [(i32, i32); PLAYERS],
    /// What goes on being added for each of them, in halves of a kN.
    pub lean: [(i8, i8); PLAYERS],
    /// How heavy their cars are in that, in steps of 20 kg.
    pub weight: [u8; PLAYERS],
    pub kickoff: u8,
    /// By team: goals, and how many tenths of what they push the ball gets.
    pub goals: [u8; 2],
    pub help: [u8; 2],
    /// The step at which the ball comes down.
    pub drops: u32,
    /// The team that has won, or 2 for nobody.
    pub over: Option<u8>,
}

impl Tug {
    pub fn of(stand: &Stand) -> Self {
        let cm = |v: f32| (v * 100.0).round();
        let half = |v: f32| (v * 2.0).round() as i8;
        let b = &stand.ball;
        Self {
            tick: stand.tick,
            place: (cm(b.x) as i16, cm(b.s) as i32),
            speed: (cm(b.vx) as i16, cm(b.vs) as i16),
            applied: stand.hands.map(|h| (tens(h.applied.0), tens(h.applied.1))),
            lean: stand.hands.map(|h| (half(h.lean.0), half(h.lean.1))),
            weight: stand.hands.map(|h| (h.weight * 50.0).round() as u8),
            kickoff: stand.kickoff,
            goals: stand.game.goals,
            help: stand.game.help,
            drops: stand.game.drops,
            over: stand.game.over.map(|o| if let Ending::Won(team) = o { team } else { 2 }),
        }
    }

    pub fn stand(&self) -> Stand {
        let m = |v: i16| f32::from(v) / 100.0;
        let half = |v: i8| f32::from(v) / 2.0;
        let lean = |i: usize| (half(self.lean[i].0), half(self.lean[i].1));
        let hand = |i: usize| Hand { applied: tonnes(self.applied[i]), lean: lean(i), weight: f32::from(self.weight[i]) / 50.0 };
        Stand {
            tick: self.tick,
            ball: Giant { x: m(self.place.0), s: self.place.1 as f32 / 100.0, vx: m(self.speed.0), vs: m(self.speed.1) },
            hands: std::array::from_fn(hand),
            kickoff: self.kickoff,
            game: Game {
                goals: self.goals,
                drops: self.drops,
                help: self.help,
                over: self.over.map(|o| if o < 2 { Ending::Won(o) } else { Ending::Draw }),
            },
        }
    }
}

fn tens(v: f32) -> i32 {
    (v * 100.0).round() as i32
}

fn tonnes(v: (i32, i32)) -> (f32, f32) {
    (v.0 as f32 / 100.0, v.1 as f32 / 100.0)
}
