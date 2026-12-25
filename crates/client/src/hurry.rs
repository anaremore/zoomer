//! A clock that runs out, which is the same in every mode: amber from half a minute, pink for the last ten
//! seconds, and it ticks with them.

use bevy::prelude::*;
use protocol::Stage;
use sim::Phase;

use crate::{
    Game, card, getaway, highway,
    audio::{Play, shots},
    clips::Told,
    hud::{ACCENT, CREAM, PINK},
    net::{Session, Status},
};

/// Seconds that are left when it gets amber, and pink.
pub const SOON: f32 = 30.0;
const NOW: f32 = 10.0;

/// The color of the time that is left.
pub fn ink(left: f32) -> Color {
    // As it is written, in whole seconds.
    match left.ceil() {
        left if left <= NOW => PINK,
        left if left <= SOON => ACCENT,
        _ => CREAM,
    }
}

/// "1:05".
pub fn clock(left: f32) -> String {
    let left = left.ceil() as u32;
    format!("{}:{:02}", left / 60, left % 60)
}

/// Whether it is up to us to pick a rule, before luck does.
pub fn picks(session: &Session) -> bool {
    let Some(room) = &session.room else { return false };
    room.night.as_ref().is_some_and(|night| matches!(night.stage, Stage::Picking { picker, .. } if picker == room.you))
}

/// Seconds that are left on the clock that is on the screen. None if there is no hurry.
pub fn left(game: &Game, session: &Session) -> Option<f32> {
    if session.status == Status::Between {
        return session.night_left.filter(|_| picks(session));
    }
    let w = &game.world;
    if game.backdrop || game.paused {
        return None;
    }
    if let Some(round) = &w.putt {
        return card::time_left(game).filter(|_| !round.done && w.phase == Phase::Playing);
    }
    getaway::time_left(game, session).or_else(|| highway::time_left(game, session))
}

/// The last ten seconds are heard, one by one.
fn tick(game: Res<Game>, session: Res<Session>, mut last: Local<u32>, mut play: MessageWriter<Play>) {
    let now = left(&game, &session).map_or(0, |left| left.ceil() as u32);
    if now != *last && (1..=NOW as u32).contains(&now) {
        play.write(Play(shots::hurry(now)));
    }
    *last = now;
}

pub fn plugin(app: &mut App) {
    // Not while a clip has its own world in the place of ours, nor before what it played is thrown away.
    app.add_systems(Update, tick.in_set(Told));
}
