//! Getaway: who has robbed something, and how the chase stands. The server is the referee.

use serde::{Deserialize, Serialize};
use sim::chase::{Chase, Ending, Spikes};

/// The round that is on. A match has one for everybody, and each of them is the robber once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heist {
    /// From 0.
    pub round: u8,
    pub of: u8,
    pub robber: u8,
}

/// How it stands, sent whenever that changes. Centimeters along the road and across it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pursuit {
    /// 255 is a bust.
    pub bar: u8,
    pub bags: u8,
    pub place: (i16, i32),
    pub in_sight: bool,
    /// Steps: see `sim::chase::Chase`.
    pub unknown: u32,
    pub van: Option<i32>,
    pub spikes: Option<Strip>,
    pub can_spike: bool,
    /// Its place in `ENDINGS`.
    pub ending: Option<u8>,
    /// Of this round, by place on the grid.
    pub points: [u16; sim::PLAYERS],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Strip {
    pub s: i32,
    pub left: bool,
    pub since: u32,
    pub used: bool,
}

const ENDINGS: [Ending; 4] = [Ending::Busted, Ending::Away, Ending::Outlasted, Ending::Gone];

impl Pursuit {
    pub fn of(chase: &Chase) -> Self {
        let cm = |v: f32| (v * 100.0).round() as i32;
        Self {
            bar: (chase.bar * 255.0) as u8,
            bags: chase.bags,
            place: (cm(chase.place.0) as i16, cm(chase.place.1)),
            in_sight: chase.in_sight,
            unknown: chase.unknown,
            van: chase.van.map(cm),
            spikes: chase.spikes.map(|s| Strip { s: cm(s.s), left: s.side < 0.0, since: s.since, used: s.used }),
            can_spike: chase.can_spike,
            ending: chase.ending.and_then(|e| ENDINGS.iter().position(|o| *o == e)).map(|i| i as u8),
            points: chase.points,
        }
    }

    pub fn chase(&self, robber: u8) -> Chase {
        let m = |v: i32| v as f32 / 100.0;
        Chase {
            robber,
            bar: f32::from(self.bar) / 255.0,
            bags: self.bags,
            place: (m(self.place.0.into()), m(self.place.1)),
            in_sight: self.in_sight,
            unknown: self.unknown,
            van: self.van.map(m),
            spikes: self.spikes.map(|s| Spikes { s: m(s.s), side: if s.left { -1.0 } else { 1.0 }, since: s.since, used: s.used }),
            can_spike: self.can_spike,
            points: self.points,
            ending: self.ending.and_then(|i| ENDINGS.get(usize::from(i)).copied()),
            ..Chase::default()
        }
    }
}
