//! Follows the server's clock, so that everyone's traffic is in the same place.

use std::{collections::VecDeque, time::Instant};

/// Samples older than this no longer count, in case the clocks drift apart.
const MEMORY: f64 = 30.0;
/// Seconds of correction per second. Far more than real clocks drift, and far
/// too little to see.
const SLEW: f64 = 0.004;
/// Errors above this are fixed at once.
const JUMP: f64 = 0.25;

struct Sample {
    at: f64,
    round_trip: f64,
    offset: f64,
}

pub struct Clock {
    base: Instant,
    samples: VecDeque<Sample>,
    /// Server time minus local time, and when it was last adjusted.
    offset: Option<f64>,
    adjusted: f64,
}

impl Clock {
    pub fn new(base: Instant) -> Self {
        Self { base, samples: VecDeque::new(), offset: None, adjusted: 0.0 }
    }

    fn local(&self, at: Instant) -> f64 {
        at.saturating_duration_since(self.base).as_secs_f64()
    }

    /// Takes in an answered ping. Times are in microseconds, `sent` since `base`.
    pub fn sample(&mut self, sent: u64, server: u64, received: Instant) {
        let at = self.local(received);
        let sent = sent as f64 / 1e6;
        let round_trip = at - sent;
        if !(0.0..10.0).contains(&round_trip) {
            return;
        }
        let offset = server as f64 / 1e6 - (sent + at) / 2.0;
        self.samples.push_back(Sample { at, round_trip, offset });
        while self.samples.front().is_some_and(|s| at - s.at > MEMORY) {
            self.samples.pop_front();
        }
    }

    /// The quickest round trip has the least room for error.
    fn best(&self) -> Option<&Sample> {
        self.samples.iter().min_by(|a, b| a.round_trip.total_cmp(&b.round_trip))
    }

    /// Latest round trip, in milliseconds.
    pub fn ping_ms(&self) -> f32 {
        self.samples.back().map_or(0.0, |s| s.round_trip as f32 * 1000.0)
    }

    /// Server time in seconds. During a match corrections are gradual; before
    /// one they are immediate.
    pub fn server_time(&mut self, at: Instant, in_match: bool) -> Option<f64> {
        let at = self.local(at);
        let target = self.best()?.offset;
        let offset = self.offset.get_or_insert(target);
        let error = target - *offset;
        if !in_match || error.abs() > JUMP {
            *offset = target;
        } else {
            let most = (at - self.adjusted).max(0.0) * SLEW;
            *offset += error.clamp(-most, most);
        }
        self.adjusted = at;
        Some(at + *offset)
    }
}
