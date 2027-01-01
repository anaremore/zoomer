//! Reads from a voice which lips go with it. All of that happens on the computer of whoever listens, from the sound that is
//! played there anyway: nothing is sent, kept or turned into words.
//!
//! Voices wait a moment before they are heard, so that a bad line doesn't tear them. In that time the thread that receives
//! them listens already, so lips are hardly later than their sound. How far the jaw opens is not decided here, see `audio::said`.

use std::{collections::{HashMap, VecDeque}, sync::Mutex, time::{Duration, Instant}};

use opus::{Channels, Decoder};
use oxivrm_lipsync::LipSync;
use protocol::{Spoken, VOICE_FRAME, VOICE_RATE};

/// Lips stay as they are for at least this long, or they would flap.
const HOLD: Duration = Duration::from_millis(80);
/// Seconds of sound in one frame.
const FRAME: f32 = VOICE_FRAME as f32 / VOICE_RATE as f32;
/// Each frame has two moments. We know the lips of so many of them, more than ever wait to be heard.
const KNOWN: usize = 128;
/// If the ear isn't there yet, the lips are those of a moment before: up to 60 ms.
const LATE: u32 = 6;
/// So many frames may be missing in a sentence.
const LOST: u16 = 3;

/// How much a moment sounds like "ah", "ee" and "oo".
type Sounds = [f32; 3];

#[derive(Default)]
pub struct Lips {
    /// Whom to listen to, by their number in the room.
    wanted: Mutex<Vec<u8>>,
    talkers: Mutex<HashMap<u8, Talker>>,
    /// What came out of it, by moment.
    known: Mutex<HashMap<u8, [Option<(u32, Sounds)>; KNOWN]>>,
}

struct Talker {
    decoder: Decoder,
    ear: LipSync,
    /// Moments since the sentence began, and those of them that the ear has not judged yet.
    count: usize,
    open: VecDeque<u32>,
    next: u16,
}

impl Lips {
    /// Forgets whoever isn't among them.
    pub fn want(&self, ids: Vec<u8>) {
        let mut wanted = self.wanted.lock().unwrap();
        if *wanted != ids {
            self.talkers.lock().unwrap().retain(|id, _| ids.contains(id));
            self.known.lock().unwrap().retain(|id, _| ids.contains(id));
            *wanted = ids;
        }
    }

    /// As it arrives.
    pub fn hear(&self, spoken: &Spoken) {
        if !self.wanted.lock().unwrap().contains(&spoken.from) {
            return;
        }
        let mut talkers = self.talkers.lock().unwrap();
        if !talkers.contains_key(&spoken.from) {
            let Ok(decoder) = Decoder::new(VOICE_RATE, Channels::Mono) else { return };
            talkers.insert(spoken.from, Talker { decoder, ear: LipSync::new(VOICE_RATE, 1), count: 0, open: VecDeque::new(), next: spoken.number });
        }
        let Some(talker) = talkers.get_mut(&spoken.from) else { return };
        let done = talker.hear(spoken);
        let mut known = self.known.lock().unwrap();
        let known = known.entry(spoken.from).or_insert([None; KNOWN]);
        for (moment, sounds) in done {
            known[moment as usize % KNOWN] = Some((moment, sounds));
        }
    }

    /// What this frame sounds like, so many seconds after it began.
    fn at(&self, id: u8, number: u16, after: f32) -> Option<Sounds> {
        let known = self.known.lock().unwrap();
        let known = known.get(&id)?;
        let moment = u32::from(number) * 2 + u32::from(after > FRAME / 2.0);
        (0..=LATE).filter_map(|late| moment.checked_sub(late)).find_map(|moment| known[moment as usize % KNOWN].filter(|k| k.0 == moment).map(|k| k.1))
    }
}

impl Talker {
    /// Those moments of which it is sure by now.
    fn hear(&mut self, spoken: &Spoken) -> Vec<(u32, Sounds)> {
        let missing = spoken.number.wrapping_sub(self.next);
        if self.count > 0 && missing > LOST {
            self.begin();
        }
        if self.count == 0 {
            _ = self.decoder.reset_state();
        } else {
            (0..missing).for_each(|i| self.push(spoken.number.wrapping_sub(missing - i), &[]));
        }
        self.push(spoken.number, &spoken.sound);
        self.next = spoken.number.wrapping_add(1);
        if spoken.last {
            self.ear.finish();
        }
        let mut done = Vec::new();
        while let Some(&moment) = self.open.front() {
            let starts = (self.count - self.open.len()) as f32 * FRAME / 2.0;
            // It knows the middle of each of its own steps, which are as long.
            if self.ear.track().end() < starts + 0.002 && !spoken.last {
                break;
            }
            self.open.pop_front();
            done.push((moment, weigh(self.ear.track().shape_at(starts + FRAME / 4.0))));
            self.ear.track_mut().forget_before(starts);
        }
        if spoken.last {
            self.begin();
        }
        done
    }

    fn push(&mut self, number: u16, bytes: &[u8]) {
        let mut sound = [0.0; VOICE_FRAME];
        let length = self.decoder.decode_float(bytes, &mut sound, false).unwrap_or(0).min(VOICE_FRAME);
        sound[length..].fill(0.0);
        // Whatever arrives was checked only for its length.
        self.ear.push(&sound.map(|x| if x.is_finite() { x.clamp(-1.5, 1.5) } else { 0.0 }));
        self.open.extend([0, 1].map(|half| u32::from(number) * 2 + half));
        self.count += 2;
    }

    /// The next one starts a sentence.
    fn begin(&mut self) {
        self.ear.reset();
        self.open.clear();
        self.count = 0;
    }
}

/// From aa, ih, ou, ee and oh. The ear hears an "ee" in many an "ah", and these weights were found with recordings of
/// twenty people and tried with those of twenty others.
fn weigh([aa, ih, ou, ee, oh]: [f32; 5]) -> [f32; 3] {
    [3.0 * aa, 0.6 * ih + ee, ou + oh]
}

/// The lips of one player as they are shown.
pub struct Shown {
    /// The frame that is heard, and since when.
    frame: Option<(u16, Instant)>,
    /// From -1, "oo", to 1, "ee", and since when.
    wide: f32,
    since: Instant,
}

impl Shown {
    pub fn new(now: Instant) -> Self {
        Self { frame: None, wide: 0.0, since: now }
    }

    pub fn wide(&self) -> f32 {
        self.wide
    }

    /// `playing` is the frame that is heard right now.
    pub fn follow(&mut self, lips: &Lips, id: u8, playing: Option<u16>, now: Instant) {
        if self.frame.map(|f| f.0) != playing {
            self.frame = playing.map(|number| (number, now));
        }
        let sounds = self.frame.and_then(|(number, since)| lips.at(id, number, (now - since).as_secs_f32()));
        let wide = sounds.map_or(0.0, wide);
        // The same ones may open further at any time.
        if wide * self.wide > 0.0 || now - self.since >= HOLD {
            if wide * self.wide <= 0.0 && wide != self.wide {
                self.since = now;
            }
            self.wide = wide;
        }
    }
}

/// Which lips go with that.
fn wide([ah, ee, oo]: [f32; 3]) -> f32 {
    let all = ah + ee + oo;
    // Noise is none of them.
    if all < 0.06 || ah >= ee.max(oo) {
        return 0.0;
    }
    let share = 0.5 + 0.5 * (ee - oo).abs() / all;
    if ee > oo { share } else { -share }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lips are ready before their sound is, and each frame has its own, also after a sentence and a gap.
    #[test]
    fn each_frame_has_the_lips_of_its_sound() {
        let mut coder = opus::Encoder::new(VOICE_RATE, Channels::Mono, opus::Application::Voip).unwrap();
        let lips = Lips::default();
        lips.want(vec![7]);
        // A buzz with the overtones of an "ee" or an "oo".
        let vowel = |i: usize, peaks: [f32; 3]| -> f32 {
            let time = i as f32 / VOICE_RATE as f32 * std::f32::consts::TAU;
            (1..28).map(|k| 130.0 * k as f32).map(|f| (time * f).sin() * peaks.iter().zip([1.0, 0.4, 0.2]).map(|(p, a)| a * (-((f - p) / 90.0).powi(2)).exp()).sum::<f32>()).sum::<f32>() * 0.12
        };
        let which = |number: usize| if number % 40 < 20 { [280.0, 2300.0, 3000.0] } else { [310.0, 800.0, 2300.0] };
        for number in 0..80 {
            let sound: Vec<f32> = (0..VOICE_FRAME).map(|i| vowel(number * VOICE_FRAME + i, which(number))).collect();
            let sound = coder.encode_vec_float(&sound, protocol::MAX_SPOKEN).unwrap();
            let last = number == 39 || number == 79;
            if number != 50 {
                lips.hear(&Spoken { from: 7, number: number as u16, last, sound: sound.into() });
                // It is about to be heard when the one after it is here.
                let heard = if last { number } else { number.saturating_sub(1) };
                assert!(number % 40 < 2 || lips.at(7, heard as u16, 0.0).is_some(), "{number}");
            }
            if number % 20 == 15 {
                let wide = wide(lips.at(7, number as u16 - 3, 0.0).unwrap());
                assert!(if number % 40 < 20 { wide > 0.4 } else { wide < -0.4 }, "{number}: {wide}");
            }
        }
        lips.want(Vec::new());
        assert!(lips.at(7, 79, 0.0).is_none());
    }
}
