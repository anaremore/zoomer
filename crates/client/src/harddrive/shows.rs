//! What is said and heard on Hard Drive. It all goes by where the car is, so nothing of it is sent.

use bevy::prelude::*;
use sim::{Phase, harddrive::{BUG, OFF, RIM}};

use super::{ROAD, mood};
use crate::{
    Game,
    audio::{Play, shots},
};

/// What is said once in a round, about 130 m before it matters.
const CALLS: [(f32, &str); 5] = [
    (310.0, "JUMP THE LOOSE BITS"), (694.0, "YOUR PIN IS 1 2 3"), (1246.0, "ONTO THE DISK\nDRIVE AROUND THE BLOCKS"), (1904.0, "HOLD ON\nHERE COMES THE SLING"),
    (2270.0, "RAMP\nUNDER THE BUG"),
];

/// What `warn` keeps in mind.
#[derive(Default)]
pub struct Told {
    /// Steps of the round so far, and where the car was.
    was: u32,
    at: f32,
    /// Which calls were made.
    calls: u8,
    /// The bug has seen whoever comes.
    seen: bool,
}

/// How loud something is that far away along the road, and from which side it comes: as far across from the car.
pub fn heard(across: f32, away: f32) -> (f32, f32) {
    (across / (3.0 + away.abs() * 0.3), 1.0 / (1.0 + away.abs() / 40.0))
}

pub fn warn(mut game: ResMut<Game>, mut play: MessageWriter<Play>, mut told: Local<Told>) {
    let w = &game.world;
    // A film is an older round, and has its own sound.
    if w.road != ROAD || game.film.is_rolling() {
        return;
    }
    let beat = w.beat(w.tick);
    let here = w.foot.map_or(w.car.s, |f| f.s);
    if beat < told.was {
        *told = Told { at: here, ..default() };
    }
    let from = std::mem::replace(&mut told.at, here);
    told.was = beat;
    let playing = w.phase == Phase::Playing && !game.paused;
    if !playing {
        return;
    }
    // The end of the disk lets go of whoever it carried: louder the more it gives.
    let rides = w.foot.is_none() && w.car.x < RIM.1;
    if rides && from < OFF.0 && here >= OFF.0 && here - from < 30.0 {
        play.write(Play(shots::rush().placed(0.0, ((RIM.1 - w.car.x) / (RIM.1 - RIM.0)).clamp(0.3, 1.0))));
    }
    let startled = mood(w).startled > 0.5;
    if startled && !told.seen {
        let (side, loud) = heard(-w.car.x, BUG.from - here);
        play.write(Play(shots::chirp().placed(side, 0.4 + 0.6 * loud)));
    }
    told.seen = startled;
    let call = CALLS.iter().enumerate().find(|(i, (s, _))| told.calls & 1 << i == 0 && (*s..*s + 40.0).contains(&here));
    if let Some((i, (_, words))) = call {
        told.calls |= 1 << i;
        play.write(Play(shots::ding()));
        game.say(*words, 1.7);
    }
}
