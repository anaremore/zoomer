//! Lip sync from sound: hears speech and tells how the mouth should look.
//!
//! It works in any language, live or on a finished recording, without network
//! access or model files. The shapes are weights for the five VRM mouth
//! expressions aa, ih, ou, ee and oh, as `oxivrm`'s `Mouth::speak` takes them.
//!
//! A finished recording:
//!
//! ```
//! # let (samples, position) = (vec![0.0; 48000], 0.5);
//! # let mut mouth = oxivrm::Mouth::default(); // avatar.expressions.mouth
//! let track = oxivrm_lipsync::analyze(&samples, 48000, 1);
//! // Every frame, with how far the sound has played:
//! mouth.speak(track.shape_at(position + mouth.ahead));
//! ```
//!
//! The shapes are smooth already. Set the `opening`, `closing` and `ahead` of
//! `Mouth` to about 0.015, or it will miss most of the short closures of p, b
//! and m.
//!
//! Sound that arrives bit by bit:
//!
//! ```
//! # let samples = vec![0.0; 480];
//! let mut lipsync = oxivrm_lipsync::LipSync::new(48000, 1);
//! // Whenever there is new sound:
//! lipsync.push(&samples);
//! // Every frame, for a microphone:
//! let shape = lipsync.shape();
//! // Or, for speech that you receive ahead of playing it:
//! let shape = lipsync.track().shape_at(1.5);
//! ```

use std::collections::VecDeque;

mod features;
mod model;

use features::{FRAMES_PER_SECOND, Listener, WINDOW};
use model::{DELAY, Model};

/// Finds the mouth shapes of a whole recording. `samples` are between -1 and 1.
/// With more than one channel, the samples of the channels take turns.
pub fn analyze(samples: &[f32], sample_rate: u32, channels: usize) -> Track {
    let mut lipsync = LipSync::new(sample_rate, channels);
    lipsync.push(samples);
    lipsync.finish();
    lipsync.track
}

/// Mouth shapes over time.
#[derive(Debug, Clone, Default)]
pub struct Track {
    /// Weights from 0 to 255.
    shapes: VecDeque<[u8; 5]>,
    /// Frames dropped from the front.
    forgotten: usize,
}

impl Track {
    /// Weights for aa, ih, ou, ee and oh at a time in seconds from the start of
    /// the sound. The mouth is closed where nothing is known.
    ///
    /// `Mouth` takes a moment to move. To make up for it, ask for the shape at
    /// `position + mouth.ahead`.
    pub fn shape_at(&self, seconds: f32) -> [f32; 5] {
        let frame = (f64::from(seconds) - WINDOW / 2.0) * FRAMES_PER_SECOND;
        if frame.is_nan() || frame <= -1.0 {
            return [0.0; 5];
        }
        let (before, part) = (frame.floor(), frame.fract() as f32);
        let get = |frame: f64| {
            let shape = (frame >= 0.0).then(|| (frame as usize).checked_sub(self.forgotten)).flatten();
            shape.and_then(|i| self.shapes.get(i)).map_or([0.0; 5], |s| s.map(|w| f32::from(w) / 255.0))
        };
        let (a, b, part) = (get(before), get(before + 1.0), part.max(0.0));
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part)
    }

    /// Up to which time the shapes are known, in seconds.
    pub fn end(&self) -> f32 {
        ((self.forgotten + self.shapes.len()) as f64 / FRAMES_PER_SECOND) as f32
    }

    /// Drops everything before a time, to save memory in streams that never end.
    /// An hour takes 1.8 MB.
    pub fn forget_before(&mut self, seconds: f32) {
        let frames = (f64::from(seconds) * FRAMES_PER_SECOND) as usize;
        // The newest shape is the one that `LipSync::shape` shows.
        let drop = frames.saturating_sub(self.forgotten).min(self.shapes.len().saturating_sub(1));
        self.shapes.drain(..drop);
        self.forgotten += drop;
    }
}

/// Finds mouth shapes while the sound is still coming in.
#[derive(Debug, Clone)]
pub struct LipSync {
    channels: usize,
    /// Sum and number of the channels of an unfinished sample.
    partial: (f32, usize),
    listener: Listener,
    model: Model,
    /// Loudness of the last frames, until the model has judged them.
    loudness: VecDeque<f32>,
    track: Track,
    sample_rate: u32,
}

impl LipSync {
    /// Prepares for sound of the given kind. Speech needs a sample rate of at
    /// least 8000, and gets no better above 16000. Rates below 1000 count as 1000.
    pub fn new(sample_rate: u32, channels: usize) -> Self {
        // No microphone comes close to the upper end, but a damaged file can say so.
        let sample_rate = sample_rate.clamp(1000, 1_000_000);
        Self {
            channels: channels.max(1),
            partial: (0.0, 0),
            listener: Listener::new(sample_rate),
            model: Model::new(),
            loudness: VecDeque::new(),
            track: Track::default(),
            sample_rate,
        }
    }

    /// Hears more sound, in pieces of any size. `samples` are between -1 and 1,
    /// and those of several channels take turns.
    pub fn push(&mut self, samples: &[f32]) {
        for sample in samples {
            self.partial.0 += sample;
            self.partial.1 += 1;
            if self.partial.1 == self.channels {
                self.hear(self.partial.0 / self.channels as f32);
                self.partial = (0.0, 0);
            }
        }
    }

    fn hear(&mut self, sample: f32) {
        self.listener.push(sample);
        let Some(features) = self.listener.next() else { return };
        self.loudness.push_back(features[features.len() - 1]);
        let shape = self.model.hear(&features);
        if self.loudness.len() > DELAY {
            // Quieter speech opens the mouth less, down to about half.
            let loudness = self.loudness.pop_front().unwrap_or(0.0);
            let strength = 0.5 + 0.5 * (1.0 + loudness * 0.7).clamp(0.0, 1.0);
            self.track.shapes.push_back(shape.map(|w| (w * strength * 255.0).round() as u8));
        }
    }

    /// The newest known shape, for sound that is heard as it comes in. It
    /// belongs to the sound of about 50 ms ago.
    pub fn shape(&self) -> [f32; 5] {
        self.track.shapes.back().map_or([0.0; 5], |shape| shape.map(|w| f32::from(w) / 255.0))
    }

    /// Everything known so far.
    pub fn track(&self) -> &Track {
        &self.track
    }

    /// Like [`track`](Self::track), for calling [`Track::forget_before`].
    pub fn track_mut(&mut self) -> &mut Track {
        &mut self.track
    }

    /// Call it when the sound has ended, so that its last moments are judged too.
    pub fn finish(&mut self) {
        let silence = WINDOW + DELAY as f64 / FRAMES_PER_SECOND;
        for _ in 0..(silence * f64::from(self.sample_rate)).ceil() as usize {
            self.hear(0.0);
        }
    }

    /// Starts over at time zero, for the next speaker or sentence.
    pub fn reset(&mut self) {
        *self = Self::new(self.sample_rate, self.channels);
    }
}
