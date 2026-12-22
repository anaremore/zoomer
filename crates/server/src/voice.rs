//! Passes on what players say. It is never kept: frames wait here for a moment
//! at most, and what is late is thrown away.

use std::{
    collections::VecDeque,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use protocol::{SPOKEN_AT_ONCE, Spoken};
use tokio::sync::Notify;

/// For three others who all talk, this is a quarter of a second.
const KEPT: usize = 40;
const TOO_LATE: Duration = Duration::from_millis(400);

/// What one player is about to hear.
#[derive(Default)]
pub struct Voicebox {
    waiting: Mutex<VecDeque<(Instant, Spoken)>>,
    pub changed: Notify,
    closed: AtomicBool,
}

impl Voicebox {
    pub fn put(&self, frame: Spoken, now: Instant) {
        let mut waiting = self.waiting.lock().unwrap();
        while waiting.len() >= KEPT {
            waiting.pop_front();
        }
        waiting.push_back((now, frame));
        drop(waiting);
        self.changed.notify_one();
    }

    /// What goes into the next message. Forgets what is too old by now.
    pub fn take(&self, now: Instant) -> Vec<Spoken> {
        let mut waiting = self.waiting.lock().unwrap();
        while waiting.front().is_some_and(|w| now.saturating_duration_since(w.0) > TOO_LATE) {
            waiting.pop_front();
        }
        let some = waiting.len().min(SPOKEN_AT_ONCE);
        waiting.drain(..some).map(|w| w.1).collect()
    }

    /// The player has left, or listens somewhere else now.
    pub fn close(&self) {
        self.closed.store(true, Relaxed);
        self.changed.notify_one();
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Relaxed)
    }
}
