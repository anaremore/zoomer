//! A bad connection, made on purpose: for tests, and to feel by hand what others have to play with.

use std::{collections::VecDeque, time::{Duration, Instant}};

/// What a line does to everything that goes through it: ms of delay each way, up to so many
/// more by chance, ms of silence every 9 s, and percent that get lost and are sent again.
#[derive(Clone, Copy, Debug)]
pub struct Trouble(pub u64, pub u64, pub u64, pub u64);

impl Trouble {
    /// `75,20,0,1`.
    pub fn read(text: &str) -> Option<Self> {
        let numbers: Vec<u64> = text.split(',').map(|n| n.trim().parse().ok()).collect::<Option<_>>()?;
        let [delay, jitter, silence, loss] = numbers[..] else { return None };
        (delay <= 1000 && jitter <= 1000 && silence < 9000 && loss <= 100).then_some(Self(delay, jitter, silence, loss))
    }
}

/// One direction of such a line.
pub struct Delay {
    trouble: Trouble,
    seed: u64,
    noise: u64,
    began: Instant,
}

impl Delay {
    pub fn new(trouble: Trouble, seed: u64) -> Self {
        Self { trouble, seed, noise: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1, began: Instant::now() }
    }

    /// When something gets there that is sent now. Nothing overtakes what was sent before it.
    pub fn due(&mut self) -> Instant {
        let Trouble(delay, jitter, silence, loss) = self.trouble;
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 7;
        self.noise ^= self.noise << 17;
        let ms = Duration::from_millis;
        let mut due = Instant::now() + ms(delay) + Duration::from_micros(self.noise % (jitter * 1000).max(1));
        // What gets lost comes again after a round trip, and everything behind it waits for that.
        if (self.noise >> 32) % 100 < loss {
            due += ms(20 + 2 * delay);
        }
        // The silence comes at a different time on every line.
        let phase = (self.began.elapsed().as_millis() as u64 + self.seed * 1700) % 9000;
        if phase < silence {
            due += ms(silence - phase);
        }
        due
    }
}

/// What is on its way to or from a server in this very game. At once, if there is no trouble.
pub struct Way<T> {
    delay: Option<Delay>,
    things: VecDeque<(Instant, T)>,
}

impl<T> Way<T> {
    pub fn new(trouble: Option<Trouble>, seed: u64) -> Self {
        Self { delay: trouble.map(|t| Delay::new(t, seed)), things: VecDeque::new() }
    }

    pub fn send(&mut self, thing: T) {
        let due = self.delay.as_mut().map_or_else(Instant::now, Delay::due);
        self.things.push_back((due, thing));
    }

    pub fn arrives(&mut self) -> Option<T> {
        let now = Instant::now();
        self.things.pop_front_if(|t| t.0 <= now).map(|t| t.1)
    }
}
