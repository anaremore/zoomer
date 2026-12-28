//! How the server itself is, for the owner's page: whether the game keeps its time, and how much memory it has. Nothing
//! here is written down.

use std::{
    sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed},
    time::Duration,
};

/// A step that begins this late, or takes this long, is one that players can feel: three of their sixty updates a
/// second are missing.
const SLOW: Duration = Duration::from_millis(50);

/// Counts the minutes of a day in which a step of the game was late.
#[derive(Default)]
pub struct Watch {
    /// The last minute that was slow, since 1970.
    minute: AtomicU64,
    day: AtomicU64,
    slow: AtomicU32,
}

impl Watch {
    /// After every step: how late it began and how long it took. `now` in seconds since 1970, `today` as the owner counts days.
    pub fn beat(&self, late: Duration, took: Duration, now: impl FnOnce() -> (u64, u64)) {
        if late + took < SLOW {
            return;
        }
        let (now, today) = now();
        if self.day.swap(today, Relaxed) != today {
            self.slow.store(0, Relaxed);
        }
        if self.minute.swap(now / 60, Relaxed) != now / 60 {
            self.slow.fetch_add(1, Relaxed);
        }
    }

    pub fn slow(&self, today: u64) -> u32 {
        if self.day.load(Relaxed) == today { self.slow.load(Relaxed) } else { 0 }
    }
}

/// Bytes of memory in use, and how many the container may have, if it says. Only Linux tells.
pub fn memory() -> Option<(u64, Option<u64>)> {
    #[cfg(target_os = "linux")]
    {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        let used = status.lines().find_map(|l| l.strip_prefix("VmRSS:"))?.trim().strip_suffix("kB")?.trim().parse::<u64>().ok()? * 1024;
        let limit = ["/sys/fs/cgroup/memory.max", "/sys/fs/cgroup/memory/memory.limit_in_bytes"].iter().find_map(|path| std::fs::read_to_string(path).ok());
        // Without a limit it says "max", or a number larger than any computer.
        let most = limit.and_then(|l| l.trim().parse::<u64>().ok()).filter(|most| *most < 1 << 50);
        Some((used, most))
    }
    #[cfg(not(target_os = "linux"))]
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_minutes_are_counted_once_each_and_only_today() {
        let watch = Watch::default();
        let ms = Duration::from_millis;
        watch.beat(ms(1), ms(2), || panic!("a step on time looks at no clock"));
        assert_eq!(watch.slow(7), 0);
        (watch.beat(ms(60), ms(0), || (600, 7)), watch.beat(ms(0), ms(80), || (630, 7)), watch.beat(ms(30), ms(30), || (660, 7)));
        assert_eq!((watch.slow(7), watch.slow(8)), (2, 0));
        watch.beat(ms(90), ms(0), || (90_000, 8));
        assert_eq!(watch.slow(8), 1);
    }
}
