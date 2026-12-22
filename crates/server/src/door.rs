//! How an update asks the server to stop, and only when that bothers nobody.

use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

/// Somebody may be on their way back in, or a match has just ended.
const QUIET: Duration = Duration::from_secs(60);

#[derive(Debug, Default)]
pub struct Door {
    wanted: AtomicBool,
    closed: AtomicBool,
    boards: AtomicBool,
    /// Since when nobody is here.
    empty: Mutex<Option<Instant>>,
}

impl Door {
    /// Close as soon as nobody has been here for a while.
    pub fn close_when_empty(&self) {
        self.wanted.store(true, Relaxed);
    }

    /// The server stopped because of us, and not because somebody told it to.
    pub fn is_closed(&self) -> bool {
        self.closed.load(Relaxed)
    }

    /// Whether the leaderboards were well then.
    pub fn had_boards(&self) -> bool {
        self.boards.load(Relaxed)
    }

    /// Many times a second, with everyone locked out while it is decided.
    pub(crate) fn may_close(&self, people: usize, boards: bool) -> bool {
        let mut empty = self.empty.lock().unwrap_or_else(|p| p.into_inner());
        if people > 0 {
            *empty = None;
            return false;
        }
        let since = *empty.get_or_insert_with(Instant::now);
        let quiet = if update::TRIAL { QUIET / 20 } else { QUIET };
        let now = self.wanted.load(Relaxed) && since.elapsed() >= quiet;
        if now {
            self.boards.store(boards, Relaxed);
            self.closed.store(true, Relaxed);
        }
        now
    }
}
