//! Getaway on the screen: what everybody has to know at a glance, what stands on the road for it,
//! and the radio. The rules are in `sim::chase`, and the server is the referee.

mod board;
mod radio;
mod stage;

use bevy::prelude::*;
use sim::{GO_TICK, TICK_RATE, World, chase::{Chase, ROUND, VAN_AT}};

use crate::{
    Game,
    net::{Player, Room, Session},
    people::Character,
};

pub use board::announce;
pub use stage::FinishGate;
#[cfg(test)]
pub use stage::{barrier, lay_by, spikes};

pub fn plugin(app: &mut App) {
    app.add_plugins((board::plugin, stage::plugin, radio::plugin));
}

/// What this player wears in the round: whoever is the robber hides their face.
pub fn dressed(w: &World, id: u8, who: Character) -> Character {
    if w.chase.is_some_and(|c| c.robber == id) { who.as_robber() } else { who }
}

/// The same for one of the others. Bots on the other side are real police, and people come as they are.
pub fn dressed_player(w: &World, p: &Player) -> Character {
    let police = p.bot && w.chase.is_some_and(|c| c.robber != p.id);
    if police { p.driver.as_police(p.id) } else { dressed(w, p.id, p.driver) }
}

/// The round that is on, for whoever is in it.
#[derive(Clone, Copy)]
struct Round<'a> {
    chase: &'a Chase,
    room: &'a Room,
    game: &'a Game,
    session: &'a Session,
    /// We are the one they are after.
    robber: bool,
}

impl<'a> Round<'a> {
    fn of(game: &'a Game, session: &'a Session) -> Option<Self> {
        let chase = game.world.chase.as_ref().filter(|_| !game.backdrop)?;
        let room = session.played()?;
        Some(Self { chase, room, game, session, robber: game.world.is_robber() && !game.onlooker })
    }

    fn player(&self, id: u8) -> Option<&'a Player> {
        self.room.players.iter().find(|p| p.id == id)
    }

    /// What to call the robber.
    fn name(&self) -> &'a str {
        self.player(self.chase.robber).map_or("Somebody", |p| &p.name)
    }

    /// Where we are, `(x, s)`.
    fn here(&self) -> (f32, f32) {
        let w = &self.game.world;
        w.foot.map_or((w.car.x, w.car.s), |f| (f.x, f.s))
    }

    /// Where the robber is as far as we know, and whether that is right now.
    fn target(&self) -> ((f32, f32), bool) {
        let seen = self.session.remotes.iter().find(|r| r.id == self.chase.robber).filter(|_| self.chase.in_sight);
        seen.map_or((self.chase.place, false), |r| ((r.car.x, r.car.s), true))
    }

    /// Meters to the nearest of the police.
    fn nearest(&self) -> Option<f32> {
        let here = self.here();
        let far = |r: &crate::net::Remote| (r.car.x - here.0).hypot(r.car.s - here.1);
        self.session.remotes.iter().map(far).min_by(f32::total_cmp)
    }

    /// Steps since the start.
    fn age(&self) -> u32 {
        self.game.world.tick.saturating_sub(GO_TICK)
    }

    /// Seconds until the police go home.
    fn left(&self) -> f32 {
        ROUND.saturating_sub(self.age()) as f32 / TICK_RATE as f32
    }

    /// Seconds until the van comes.
    fn van_in(&self) -> f32 {
        let police = self.room.players.iter().filter(|p| p.playing && p.id != self.chase.robber).count();
        VAN_AT[police.clamp(1, 3) - 1].saturating_sub(self.age()) as f32 / TICK_RATE as f32
    }

    /// Seconds for which nobody knows the robber's car.
    fn unknown(&self) -> Option<u32> {
        let left = self.chase.unknown.saturating_sub(self.game.world.tick);
        (left > 0).then(|| left.div_ceil(TICK_RATE))
    }
}

/// Seconds that are left of the round that is on.
pub fn time_left(game: &Game, session: &Session) -> Option<f32> {
    Round::of(game, session).filter(|round| round.chase.ending.is_none()).map(|round| round.left())
}
