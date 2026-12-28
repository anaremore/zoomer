//! A walk through the menus (`--menu-shots`) has the same pictures each time. So nothing in it may hang on what the
//! clock says at the start, nor on how long other threads take.

use bevy::tasks::{AsyncComputeTaskPool, Task};
use std::{
    sync::LazyLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Asked long before the walk begins, by whatever rolls dice at the start.
static WALKS: LazyLock<bool> = LazyLock::new(|| std::env::args().any(|a| a == "--menu-shots"));

pub fn walks() -> bool {
    *WALKS
}

/// The nanoseconds of the clock, for what may be another way each time. In a walk it never is.
pub fn chance() -> u64 {
    if *WALKS { 482_100 } else { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64) }
}

/// Has something made on another thread while the game goes on. A walk waits for it, so that it is there in the
/// same picture each time.
pub fn aside<T: Send + 'static>(work: impl Future<Output = T> + Send + 'static) -> Task<T> {
    let task = AsyncComputeTaskPool::get().spawn(work);
    while *WALKS && !task.is_finished() {
        std::thread::sleep(Duration::from_millis(1));
    }
    task
}
