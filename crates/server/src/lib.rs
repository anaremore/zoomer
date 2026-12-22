//! The multiplayer server: rooms in memory, one port, no database.

mod http;
mod limits;
mod outbox;
mod rooms;
mod traffic;

use std::time::Duration;

pub use http::run;

#[derive(Clone, Debug)]
pub struct Config {
    /// Read the player's address from `X-Forwarded-For`. Only safe when every
    /// connection comes through our own proxy.
    pub trust_proxy: bool,
    pub max_rooms: usize,
    /// All open connections, and those from one address.
    pub max_connections: usize,
    pub max_per_address: usize,
    /// For the others, once the first player has finished.
    pub finish_limit: Duration,
    /// How long a lost player's place is kept.
    pub reconnect: Duration,
    /// A connection that says nothing for this long is treated as lost.
    pub silence: Duration,
    /// Rooms where nobody does anything are closed.
    pub idle: Duration,
    /// A match nobody finishes ends after this.
    pub match_limit: Duration,
    /// No honest result can be quicker.
    pub fastest: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            trust_proxy: false,
            max_rooms: 200,
            max_connections: 1000,
            max_per_address: 8,
            finish_limit: Duration::from_secs(60),
            reconnect: Duration::from_secs(15),
            silence: Duration::from_secs(8),
            idle: Duration::from_secs(30 * 60),
            match_limit: Duration::from_secs(10 * 60),
            fastest: Duration::from_secs(25),
        }
    }
}
