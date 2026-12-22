//! The client's side of multiplayer. The menus read [`Session`] and send
//! [`Request`]s; the networking code is the only writer of `Session`.

#![allow(dead_code)] // The menus don't show everything yet.

mod auto;
mod client;
mod clock;
mod link;
#[cfg(test)]
mod tests;
mod track;
mod view;

use bevy::{app::AppExit, prelude::*, time::Real};

use crate::{
    Game,
    settings::{MatchSetup, Screen, Settings},
    signals::Signals,
};
pub use auto::Auto;
use client::Client;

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
    pub driver: crate::people::Character,
    pub plate: crate::plate::Plate,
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
    /// Who hears whom during a match.
    pub hear: protocol::Hear,
}

/// Something that was said.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub number: u32,
    pub from: u8,
    pub name: String,
    pub color: u8,
    pub text: String,
    /// One of the ready-made phrases, which also show up over the car.
    pub phrase: bool,
    /// When it got here.
    pub at: std::time::Instant,
}

/// Lines of chat kept for reading back.
const CHAT_KEPT: usize = 50;

/// Another player's car and ball, already smoothed for this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Remote {
    pub id: u8,
    pub kind: sim::CarKind,
    pub car: sim::Vec3,
    pub car_speed: f32,
    /// Direction of travel compared to the road, and how far the body is turned
    /// away from it. As in `sim::Car`.
    pub yaw: f32,
    pub drift: f32,
    /// Angle of the front wheels.
    pub steered: f32,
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
    /// How old the last news of the other cars is, on average. They are drawn
    /// where they should be by now.
    pub remote_age_ms: f32,
    /// A match is running that you joined too late for. `status` is `Lobby`.
    pub waiting: bool,
    /// The connection dropped and is being restored. `status` stays as it was.
    pub reconnecting: bool,
    /// Seconds until the match ends, once somebody has finished.
    pub time_left: Option<f32>,
    /// Oldest first.
    pub chat: Vec<Said>,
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
    Say(protocol::Say),
    /// Host only.
    SetHear(protocol::Hear),
}

/// The connection, for the few places outside this module that need it.
#[derive(Resource, Default)]
pub struct Online(Client);

/// What [`Online::due`] wants from the game this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Due {
    /// Steps to run, to keep the world on the server's clock.
    pub steps: u32,
    /// How many of them the player steers. After a long hitch the car coasts
    /// through the rest instead of repeating an old input.
    pub steered: u32,
}

/// Steps per frame at most. After a hitch longer than this many steps the
/// world catches up over several frames.
const MAX_STEPS: u32 = 2 * sim::TICK_RATE;
const MAX_STEERED: u32 = sim::TICK_RATE / 4;

impl Online {
    /// None outside multiplayer matches, or when `tick` shows that the menus
    /// have put another world in place of the match's. Every step is still 1/240 s, however
    /// late the frame is, so nothing can pass through traffic.
    pub fn due(&mut self, frame: std::time::Instant, tick: u32) -> Option<Due> {
        if !self.0.owns(tick) {
            return None;
        }
        let target = self.0.tick(frame)? as u32;
        let steps = target.saturating_sub(tick).min(MAX_STEPS);
        let steered = if self.0.in_play(tick) { steps.min(MAX_STEERED) } else { 0 };
        Some(Due { steps, steered })
    }

    /// Brings the world up to date with what others did. Call before stepping it.
    pub fn settle(&mut self, world: &mut sim::World) {
        self.0.settle(world);
    }

    /// Call after every step of the world.
    pub fn stepped(&mut self, world: &mut sim::World, events: &[sim::Event]) {
        self.0.stepped(world, events);
    }
}

/// Reads the network. Runs before the game moves.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Receive;

pub fn plugin(app: &mut App) {
    app.init_resource::<Session>()
        .init_resource::<Online>()
        .add_message::<Request>()
        .add_plugins((auto::plugin, view::plugin))
        .add_systems(Update, receive.in_set(Receive))
        .add_systems(Last, leave_on_exit);
}

fn receive(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    signals: Res<Signals>,
    auto: Res<Auto>,
    mut requests: MessageReader<Request>,
    mut online: ResMut<Online>,
    mut session: ResMut<Session>,
    mut game: ResMut<Game>,
    mut screen: ResMut<NextState<Screen>>,
) {
    let session = &mut *session;
    let flag = |on: bool, bit: u8| if on { bit } else { 0 };
    online.0.signals =
        flag(signals.horn, protocol::HORN) | flag(signals.siren, protocol::SIREN);
    for request in requests.read() {
        online.0.request(request, &settings, session);
    }
    online.0.dress(&settings);
    let error = session.error.clone();
    let now = time.last_update().unwrap_or_else(std::time::Instant::now);
    if let Some(setup) = online.0.update(now, session) {
        game.begin(setup, online.0.car(), auto.on);
        // Everyone sees the introduction, in step with the server's clock.
        game.line_up(online.0.slot());
        screen.set(Screen::Playing);
    }
    if session.status == Status::Playing
        && session.error != error
        && let Some(error) = &session.error
    {
        game.say(error.clone(), 2.5);
    }
}

fn leave_on_exit(mut exits: MessageReader<AppExit>, mut online: ResMut<Online>) {
    if exits.read().next().is_some() {
        online.0.close();
    }
}
