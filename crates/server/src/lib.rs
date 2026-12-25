//! The multiplayer server: rooms in memory and one port. Only the leaderboards, and letters
//! to friends who are away, are kept on disk, if that is turned on.

mod boards;
mod bots;
mod config;
mod contact;
mod door;
mod friends;
mod home;
mod http;
mod limits;
mod lives;
mod outbox;
mod rooms;
mod signal;
mod traffic;
mod voice;

pub use boards::tend;
pub use config::{Config, Preset};
pub use door::Door;
pub use home::Home;
pub use http::run;
