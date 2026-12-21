//! The client's side of multiplayer. The menus read [`Session`] and send
//! [`Request`]s; the networking code is the only writer of `Session`.

#![allow(dead_code)] // Filled in by the multiplayer work.

use bevy::prelude::*;

use crate::settings::MatchSetup;

pub const MAX_PLAYERS: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Offline,
    Connecting,
    Lobby,
    Playing,
    /// Everyone has holed out or run out of time.
    Results,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub id: u8,
    pub name: String,
    /// Index into the player colors, unique within a room.
    pub color: u8,
    pub car: sim::CarKind,
    pub ready: bool,
    pub connected: bool,
    pub result: Option<PlayerResult>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerResult {
    pub time: f32,
    pub strokes: u32,
    pub style_strokes: u32,
    pub score: f32,
    pub holed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub code: String,
    pub you: u8,
    pub host: u8,
    pub setup: MatchSetup,
    pub players: Vec<Player>,
}

/// Another player's car and ball, already smoothed for this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Remote {
    pub id: u8,
    pub kind: sim::CarKind,
    pub car: sim::Vec3,
    pub car_speed: f32,
    pub yaw: f32,
    pub boosting: bool,
    pub horn: bool,
    pub siren: bool,
    pub crashed: bool,
    pub ball: sim::Vec3,
    pub ball_speed: f32,
}

#[derive(Resource, Default)]
pub struct Session {
    pub status: Status,
    pub room: Option<Room>,
    pub remotes: Vec<Remote>,
    /// Shown to the player, in plain words.
    pub error: Option<String>,
    pub ping_ms: f32,
}

#[derive(Message, Clone, Debug, PartialEq)]
pub enum Request {
    Create,
    Join(String),
    SetReady(bool),
    SetColor(u8),
    SetCar(sim::CarKind),
    /// Host only.
    SetSetup(MatchSetup),
    /// Host only.
    Start,
    /// Host only: back to the lobby after results.
    Rematch,
    Leave,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Session>().add_message::<Request>();
}
