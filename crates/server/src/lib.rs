//! The multiplayer server: rooms in memory and one port. Only the leaderboards, letters to friends
//! who are away and what players report are kept on disk, if that is turned on. Whoever runs it has pages at `/admin`.

mod boards;
mod bots;
mod config;
mod contact;
mod discord;
mod door;
mod friends;
mod home;
mod http;
mod limits;
mod lives;
mod outbox;
mod pages;
mod reports;
mod rooms;
mod signal;
mod state;
mod traffic;
mod voice;

pub use boards::tend;
/// What the bots wear, for the game to check that it still understands them.
#[doc(hidden)]
pub fn looks_of_bots() -> Vec<protocol::Look> {
    bots::CAST.iter().map(|a| a.look()).collect()
}
pub use config::{Config, Preset};
pub use door::Door;
pub use home::Home;
pub use http::run;
