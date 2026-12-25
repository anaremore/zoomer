//! How good a player's connection is, for the icon beside their name. The server measures by its own clock: it
//! notes when each pong goes out and waits for it to come back. A made-up answer counts for nothing, and none at all is as
//! bad as a slow one. A changed game can still leave out its slow answers, which fools nobody but those who look at the
//! icon: what `contact.rs` goes by is another measure, and doesn't know of this one.

use std::collections::VecDeque;

use protocol::Signal;

/// So many of the last round trips count, and it takes this many to say anything good.
const KEPT: usize = 8;
const FEWEST: usize = 4;
/// So many pongs can be on their way at once. A game begins with a quick series of ten.
const OPEN: usize = 16;
/// No answer for this long is as good as a slow one, in microseconds.
const SILENCE: u64 = 3_000_000;
/// From this many milliseconds on it is fair or poor, and below the second number it is better again.
const FAIR: (u64, u64) = (100, 80);
const POOR: (u64, u64) = (200, 160);
/// A poor one is told anew once it is this much different, in tens of milliseconds.
const DIFFERENT: u8 = 3;

#[derive(Default)]
pub struct Answers {
    /// When those pongs went out that haven't come back. Oldest first.
    asked: VecDeque<u64>,
    took: VecDeque<u64>,
    /// When the last one came back.
    heard: u64,
    signal: Option<Signal>,
}

impl Answers {
    /// A pong with this time in it goes out.
    pub fn ask(&mut self, now: u64) {
        if self.asked.len() >= OPEN {
            self.asked.pop_front();
        }
        self.asked.push_back(now);
    }

    /// One came back. Made-up times and those that were here before don't count.
    pub fn answer(&mut self, stamp: u64, now: u64) {
        let Some(at) = self.asked.iter().position(|a| *a == stamp) else { return };
        // Those before it were replaced by newer ones and never went out.
        self.asked.drain(..=at);
        if self.took.len() >= KEPT {
            self.took.pop_front();
        }
        self.took.push_back(now.saturating_sub(stamp));
        self.heard = now;
    }

    /// None while too little is known.
    pub fn judge(&mut self, now: u64) -> Option<Signal> {
        if self.took.len() < FEWEST {
            // Unless what was asked first is still open.
            if self.asked.front().is_some_and(|at| now.saturating_sub(*at) >= SILENCE) {
                self.signal = Some(Signal::Poor { tens: Signal::MOST });
            }
            return self.signal;
        }
        let mut took: Vec<u64> = self.took.iter().copied().collect();
        took.sort_unstable();
        // Two hiccups out of eight are forgiven.
        let usual = took[took.len() - 1 - took.len() / 4];
        let quiet = now.saturating_sub(self.heard);
        let ms = if quiet >= SILENCE { usual.max(quiet) } else { usual } / 1000;
        let was = self.signal;
        let poor = matches!(was, Some(Signal::Poor { .. }));
        let better = matches!(was, None | Some(Signal::Good));
        let new = if ms >= if poor { POOR.1 } else { POOR.0 } {
            Signal::Poor { tens: ((ms + 5) / 10).min(Signal::MOST.into()) as u8 }
        } else if ms >= if better { FAIR.0 } else { FAIR.1 } {
            Signal::Fair
        } else {
            Signal::Good
        };
        self.signal = match (was, new) {
            (Some(Signal::Poor { tens: a }), Signal::Poor { tens: b }) if a.abs_diff(b) < DIFFERENT => was,
            _ => Some(new),
        };
        self.signal
    }

    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.took.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signal_forgives_hiccups_and_never_flickers() {
        let (mut answers, mut now) = (Answers::default(), 0);
        let mut trips = |answers: &mut Answers, all: &[u64]| {
            let judge = |ms: &u64| {
                now += 1_000_000;
                answers.ask(now);
                answers.answer(now, now + ms * 1000);
                answers.judge(now + ms * 1000)
            };
            all.iter().map(judge).collect::<Vec<_>>()
        };
        let (good, fair, poor) = (Some(Signal::Good), Some(Signal::Fair), |tens| Some(Signal::Poor { tens }));
        assert_eq!(trips(&mut answers, &[40; 5]), [None, None, None, good, good]);
        assert_eq!(trips(&mut answers, &[900, 40, 40, 40, 900, 40, 40, 40]), [good; 8]);
        assert_eq!(trips(&mut answers, &[300; 8])[7], poor(30));
        // Between where it gets poor and where it is fair again.
        assert!(trips(&mut answers, &[170, 190].repeat(10)).iter().all(|s| matches!(s, Some(Signal::Poor { .. }))));
        assert_eq!(trips(&mut answers, &[120; 8])[7], fair);
        assert!(trips(&mut answers, &[170, 190, 85].repeat(8)).iter().all(|s| *s == fair));
        // And no answer at all.
        let last = answers.heard;
        assert_eq!([2, 4, 60].map(|s| answers.judge(last + s * 1_000_000)), [fair, poor(100), poor(100)]);
        // Nor does it help never to answer.
        let mut mute = Answers::default();
        mute.ask(0);
        assert_eq!([2, 4].map(|s| mute.judge(s * 1_000_000)), [None, poor(100)]);
    }
}
