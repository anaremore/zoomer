//! Watching a match without being in it. Our world runs along like that of somebody who is done:
//! everything in it moves, and nothing we do counts. Our car, which nobody sees, goes along with
//! the one we look at, so that the camera and the ears are where they would be behind it.

use protocol::Share;
use sim::{Car, DT, GO_TICK, Phase, World};

use super::Session;
use crate::Game;

/// Straight to where the match is. What isn't where it would be by itself, the server tells.
pub fn skip_to(world: &mut World, tick: u32) -> u32 {
    (world.tick, world.time) = (tick, tick as f32 * DT);
    stand_aside(world);
    tick
}

/// The same for somebody who drives: at a meet nobody has to be there from the start.
pub fn drive_in(world: &mut World, tick: u32) -> u32 {
    (world.tick, world.time) = (tick, tick as f32 * DT);
    tick
}

/// From the start on nobody drives here.
pub fn stand_aside(world: &mut World) {
    if world.tick + 1 >= GO_TICK {
        world.phase = Phase::Done;
        world.played = world.tick.saturating_sub(GO_TICK);
        world.clock = world.played as f32 * DT;
    }
}

/// In mini golf whoever is done with the last hole stays there, but we go on with the others.
pub fn next_hole(world: &mut World, room: &protocol::Room, you: u8) {
    let Some((hole, at)) = world.putt.and_then(|r| r.next).filter(|n| world.tick >= n.1) else { return };
    if let Some(round) = &mut world.putt {
        (round.hole, round.since, round.next) = (hole, at, None);
    }
    Share::line_up(room, you, world);
}

/// Puts our car where the one is that we look at. Call it once the others are where they are now.
pub fn ride_along(game: &mut Game, session: &Session) {
    // Cut Up has a way of its own: see `highway::watch`.
    if !game.onlooker || game.world.phase != Phase::Done || game.world.is_cut_up() {
        return;
    }
    let watched = game.spectates.and_then(|id| session.remotes.iter().find(|r| r.id == id));
    let Some(r) = watched.or(session.remotes.first()) else { return };
    let mut car = Car::new(r.kind);
    (car.x, car.s, car.yaw, car.drift) = (r.car.x, r.car.s, r.yaw, r.drift);
    (car.speed, car.steered, car.boosting, car.damage) = (r.car_speed, r.steered, r.boosting, r.damage);
    game.world.car = car;
}
