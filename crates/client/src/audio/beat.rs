//! Listens to the music on its way to the speakers and finds its beat, so that whoever
//! dances can keep time. Works with any track, because players can add their own.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// A beat that is heard at `when`, and the seconds from one to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    pub when: Instant,
    pub period: f32,
}

pub type Shared = Arc<Mutex<Option<Beat>>>;

/// Loudness jumps this often. The music thread hands over 512 frames at a time.
const HISTORY: f32 = 7.0;
/// Seconds between beats: 78 to 165 of them a minute.
const PERIODS: (f32, f32) = (0.363, 0.77);

pub struct Listener {
    pub beat: Shared,
    low: [f32; 2],
    before: f32,
    jumps: VecDeque<f32>,
    /// Seconds of music in one of them.
    step: f32,
    since: f32,
}

impl Listener {
    pub fn new(beat: Shared) -> Self {
        Self { beat, low: [0.0; 2], before: 0.0, jumps: VecDeque::new(), step: 0.01, since: 0.0 }
    }

    /// Something else is playing from here on.
    pub fn forget(&mut self) {
        self.jumps.clear();
        self.since = 0.0;
        self.tell(None);
    }

    fn tell(&self, beat: Option<Beat>) {
        if let Ok(mut to) = self.beat.lock() {
            *to = beat;
        }
    }

    /// `ahead` is how many seconds later the end of this piece is heard.
    pub fn hear(&mut self, piece: &[[f32; 2]], rate: f32, ahead: f32) {
        self.step = piece.len() as f32 / rate.max(8000.0);
        let mut bass = 0.0;
        let mut all = 0.0;
        // Kick drums live below 150 Hz or so.
        let soft = (150.0 * std::f32::consts::TAU / rate.max(8000.0)).min(1.0);
        for frame in piece {
            let x = (frame[0] + frame[1]) * 0.5;
            self.low[0] += (x - self.low[0]) * soft;
            self.low[1] += (self.low[0] - self.low[1]) * soft;
            bass += self.low[1] * self.low[1];
            all += x * x;
        }
        let n = piece.len() as f32;
        let loud = (1e-5 + (bass * 3.0 + all * 0.4) / n).ln();
        self.jumps.push_back((loud - self.before).clamp(0.0, 3.0));
        self.before = loud;
        let most = (HISTORY / self.step) as usize;
        while self.jumps.len() > most {
            self.jumps.pop_front();
        }
        self.since += self.step;
        if self.since > 0.5 && self.jumps.len() as f32 * self.step > 2.5 {
            self.since = 0.0;
            let found = find(self.jumps.make_contiguous(), self.step);
            let now = Instant::now() + Duration::from_secs_f32(ahead.clamp(0.0, 2.0));
            let beat = found.and_then(|(period, ago)| Some(Beat { when: now.checked_sub(Duration::from_secs_f32(ago))?, period }));
            self.tell(beat);
        }
    }
}

/// The seconds between two beats, and how long ago the last one was.
fn find(jumps: &[f32], step: f32) -> Option<(f32, f32)> {
    let mean = jumps.iter().sum::<f32>() / jumps.len() as f32;
    let x: Vec<f32> = jumps.iter().map(|j| j - mean).collect();
    let power: f32 = x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32;
    if power < 1e-6 {
        return None;
    }
    // How much it looks like itself this much later.
    let alike = |lag: f32| -> f32 {
        let (whole, part) = (lag as usize, lag.fract());
        let n = x.len().saturating_sub(whole + 1);
        if n < x.len() / 5 {
            return 0.0;
        }
        (0..n).map(|i| x[i] * (x[i + whole] * (1.0 - part) + x[i + whole + 1] * part)).sum::<f32>() / n as f32 / power
    };
    let score = |period: f32| {
        let lag = period / step;
        let all = alike(lag) + 0.8 * alike(lag * 2.0) + 0.6 * alike(lag * 4.0);
        // People tap along at about 118 a minute.
        all * (-((period / 0.508).ln() * 1.1).powi(2)).exp()
    };
    let steps = 90;
    let periods = (0..=steps).map(|i| PERIODS.0 * (PERIODS.1 / PERIODS.0).powf(i as f32 / steps as f32));
    let (mut period, best) = periods.map(|p| (p, score(p))).max_by(|a, b| a.1.total_cmp(&b.1))?;
    if best < 0.12 {
        return None;
    }
    // Closer, because small mistakes add up.
    let fine = (-8..=8).map(|i| period * (1.0 + i as f32 * 0.0011));
    period = fine.map(|p| (p, score(p))).max_by(|a, b| a.1.total_cmp(&b.1))?.0;
    let phases = 32;
    let ago = (0..phases).map(|k| {
        let ago = period * k as f32 / phases as f32;
        let mut sum = 0.0;
        for n in 0..12 {
            let back = (ago + n as f32 * period) / step;
            let i = x.len() as f32 - 1.0 - back;
            if i < 1.0 {
                break;
            }
            // A jump can be a little early or late.
            sum += x[i as usize].max(x[i as usize - 1] * 0.7) * 0.93_f32.powi(n);
        }
        (ago, sum)
    });
    let ago = ago.max_by(|a, b| a.1.total_cmp(&b.1))?.0;
    Some((period, ago))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_the_beat_of_a_drum() {
        for (rate, bpm) in [(48000.0, 100.0), (44100.0, 128.0), (48000.0, 141.0)] {
            let shared = Shared::default();
            let mut ear = Listener::new(shared.clone());
            let period = 60.0 / bpm;
            let mut frame = 0_u32;
            for _ in 0..(8.0 * rate / 512.0) as usize {
                let piece: Vec<[f32; 2]> = (0..512).map(|_| {
                    let t = frame as f32 / rate;
                    frame += 1;
                    let since = t % period;
                    // A kick on the beat, a hat between two, and somebody humming.
                    let kick = (since * 55.0 * 6.28).sin() * (-since * 14.0).exp() * 0.6;
                    let hat = if (since - period / 2.0).abs() < 0.01 { ((frame * 7919) % 100) as f32 / 700.0 } else { 0.0 };
                    [kick + hat + (t * 220.0 * 6.28).sin() * 0.05; 2]
                }).collect();
                ear.hear(&piece, rate, 0.0);
            }
            let beat = shared.lock().unwrap().expect("there is one");
            assert!((beat.period / period - 1.0).abs() < 0.012, "{bpm}: {}", 60.0 / beat.period);
        }
    }
}
