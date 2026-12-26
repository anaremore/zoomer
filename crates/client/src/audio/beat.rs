//! Listens to the music on its way to the speakers and finds its beat, so that whoever
//! dances can keep time, and its heavy bass notes, for those with a car full of speakers.
//! Works with any track, because players can add their own.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, atomic::{AtomicU32, Ordering}},
    time::{Duration, Instant},
};

/// A beat that is heard at `when`, and the seconds from one to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    pub when: Instant,
    pub period: f32,
}

/// A bass note that is heard at `when`, and how heavy it is next to the heaviest ones around, 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thump {
    pub when: Instant,
    pub hard: f32,
}

/// What the music thread tells everybody else.
#[derive(Clone, Default)]
pub struct Shared {
    beat: Arc<Mutex<Option<Beat>>>,
    thumps: Arc<Mutex<VecDeque<Thump>>>,
    song: Arc<AtomicU32>,
}

impl Shared {
    pub fn beat(&self) -> Option<Beat> {
        self.beat.lock().ok().and_then(|b| *b)
    }

    /// A number that every song has of its own, always the same one. 0 before there is any.
    pub fn song(&self) -> u32 {
        self.song.load(Ordering::Relaxed)
    }

    pub fn begins(&self, name: &str) {
        let number = name.bytes().fold(0x811C_9DC5u32, |all, b| (all ^ u32::from(b)).wrapping_mul(0x0100_0193));
        // The last digits of the names in one folder are all that differs, so those have to count.
        self.song.store((number ^ number >> 15).max(1), Ordering::Relaxed);
    }

    /// The heaviest note that began since the last time somebody asked.
    pub fn thump(&self) -> Option<Thump> {
        let mut all = self.thumps.lock().ok()?;
        let now = Instant::now();
        let mut most: Option<Thump> = None;
        while let Some(next) = all.pop_front_if(|t| t.when <= now) {
            most = most.filter(|m| m.hard >= next.hard).or(Some(next));
        }
        most
    }
}

/// Loudness jumps this often. The music thread hands over 512 frames at a time.
const HISTORY: f32 = 7.0;
/// Seconds between two heavy notes at least, and how much louder than just before one has to be.
const APART: f32 = 0.20;
const LOUDER: f32 = 1.7;
/// Those that are less than this next to the heaviest ones are not worth a push. And how much of what counts as
/// heavy is left after a second.
const HEAVY: f32 = 0.45;
const FORGETS: f32 = 0.93;
/// Pieces of music in which a note gets as loud as it will.
const RISES: u8 = 4;
/// Quieter than this there is no bass at all.
const SILENCE: f32 = 2e-4;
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
    deep: Deep,
}

/// How loud the bass is, was a moment ago, and gets at most.
#[derive(Default)]
struct Deep {
    before: f32,
    most: f32,
    rest: f32,
    /// One that has begun, and for how many more pieces it can get louder.
    note: Option<(Instant, f32, u8)>,
}

impl Listener {
    pub fn new(beat: Shared) -> Self {
        Self { beat, low: [0.0; 2], before: 0.0, jumps: VecDeque::new(), step: 0.01, since: 0.0, deep: Deep::default() }
    }

    /// Something else is playing from here on.
    pub fn forget(&mut self) {
        self.jumps.clear();
        self.since = 0.0;
        self.deep = Deep::default();
        self.tell(None);
        if let Ok(mut all) = self.beat.thumps.lock() {
            all.clear();
        }
    }

    fn tell(&self, beat: Option<Beat>) {
        if let Ok(mut to) = self.beat.beat.lock() {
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
        self.feel((bass / n).sqrt(), Instant::now() + Duration::from_secs_f32((ahead - self.step).clamp(0.0, 2.0)));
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

impl Listener {
    /// The bass is this loud in a piece that is heard then.
    fn feel(&mut self, loud: f32, when: Instant) {
        let deep = &mut self.deep;
        deep.rest -= self.step;
        deep.most = (deep.most * FORGETS.powf(self.step)).max(loud);
        if deep.note.is_none() && loud > SILENCE && loud > deep.most * HEAVY && loud > deep.before * LOUDER && deep.rest <= 0.0 {
            deep.rest = APART;
            deep.note = Some((when, loud, RISES));
        }
        // It is only as heavy as it gets, and there is time to see that before anybody hears it.
        if let Some((when, peak, left)) = deep.note {
            let peak = peak.max(loud);
            deep.note = (left > 0).then(|| (when, peak, left - 1));
            if left == 0 && let Ok(mut all) = self.beat.thumps.lock() {
                // Nobody asks while the game is held up.
                while all.len() > 40 {
                    all.pop_front();
                }
                all.push_back(Thump { when, hard: (peak / deep.most).min(1.0) });
            }
        }
        // Follows quickly down and slowly up, so that a note counts once it stands out.
        let share = (self.step / if loud < deep.before { 0.05 } else { 0.09 }).min(1.0);
        deep.before += (loud - deep.before) * share;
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

    /// A drum twice a second, every fourth time much louder, over a long note that must not count.
    #[test]
    fn heavy_notes_are_felt_once_each_and_the_heaviest_most() {
        let shared = Shared::default();
        let mut listener = Listener::new(shared.clone());
        let mut hits = Vec::new();
        let mut clock = 0u32;
        while clock < 48_000 * 12 {
            let piece: Vec<[f32; 2]> = (0..512).map(|i| {
                let t = (clock + i) as f32 / 48_000.0;
                let (beat, since) = ((t * 2.0) as u32, (t * 2.0).fract() / 2.0);
                let loud = if beat.is_multiple_of(4) { 0.9 } else { 0.55 };
                let drum = (since * 55.0 * std::f32::consts::TAU).sin() * (-since * 14.0).exp() * loud;
                [drum + 0.03 * (t * 80.0 * std::f32::consts::TAU).sin(); 2]
            }).collect();
            listener.hear(&piece, 48_000.0, 0.0);
            hits.extend(shared.thumps.lock().unwrap().drain(..).map(|t| (clock as f32 / 48_000.0, t.hard)));
            clock += 512;
        }
        assert!((22..=25).contains(&hits.len()), "{hits:?}");
        for (at, hard) in hits.iter().skip(4) {
            let first = (at * 2.0).round() as u32 % 4 == 0;
            assert_eq!(first, *hard > 0.85, "{at} {hard}");
        }
    }
}
