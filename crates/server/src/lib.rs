//! The multiplayer server: rooms in memory and one port. Only the leaderboards are kept on
//! disk, if they are turned on.

mod boards;
mod config;
mod http;
mod limits;
mod lives;
mod outbox;
mod rooms;
mod traffic;
mod voice;

pub use boards::tend;
pub use config::{Config, Preset};
pub use http::run;
