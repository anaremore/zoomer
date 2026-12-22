//! The multiplayer server: rooms in memory, one port, no database.

mod config;
mod http;
mod limits;
mod lives;
mod outbox;
mod rooms;
mod traffic;
mod voice;

pub use config::{Config, Preset};
pub use http::run;
