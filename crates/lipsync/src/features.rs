//! Turns sound into what the model listens to: how loud each of 24 frequency
//! bands is, a hundred times per second.

use std::{collections::VecDeque, f32::consts::PI};

pub(crate) const BANDS: usize = 24;
/// The bands, and the loudness of the whole frame.
pub(crate) const FEATURES: usize = BANDS + 1;
pub(crate) const FRAMES_PER_SECOND: f64 = 100.0;
/// Seconds of sound that one frame looks at.
pub(crate) const WINDOW: f64 = 0.025;

const LOWEST: f32 = 100.0;
const HIGHEST: f32 = 7500.0;
/// Power of what counts as no sound at all, 80 dB below full scale.
const NOTHING: f32 = 1e-8;
/// The speaker is assumed to be at least this loud (as a logarithm, -50 dB), so
/// that faint noise is not mistaken for a quiet voice.
const QUIETEST_VOICE: f32 = -11.5;

/// Cuts sound into frames and measures them.
#[derive(Debug, Clone)]
pub(crate) struct Listener {
    rate: f64,
    /// Samples from the start of the next frame on.
    waiting: VecDeque<f32>,
    /// Samples to pass over before the next frame starts.
    skip: usize,
    /// Number of the next frame.
    frame: u64,
    window: Vec<f32>,
    /// Makes the measured power independent of rate and window.
    scale: f32,
    /// First FFT bin of each band, and the weights from there on.
    bands: Vec<(usize, Vec<f32>)>,
    twiddles: Vec<[f32; 2]>,
    fft: Vec<[f32; 2]>,
    /// How loud the voice is, as the logarithm of its power. Follows loud
    /// passages quickly and drops slowly in quiet ones.
    voice: f32,
}

impl Listener {
    pub fn new(rate: u32) -> Self {
        let rate = f64::from(rate);
        let len = (rate * WINDOW).round() as usize;
        let window: Vec<f32> =
            (0..len).map(|i| 0.5 - 0.5 * (2.0 * PI * (i as f32 + 0.5) / len as f32).cos()).collect();
        let size = len.next_power_of_two().max(2);
        let power = window.iter().map(|w| w * w).sum::<f32>();

        let mel = |hz: f32| (1.0 + hz / 700.0).ln();
        let step = (mel(HIGHEST) - mel(LOWEST)) / (BANDS + 1) as f32;
        let bin = |i: usize| mel(i as f32 * rate as f32 / size as f32);
        let bands = (1..=BANDS)
            .map(|band| {
                let center = mel(LOWEST) + step * band as f32;
                let weight = |i: usize| 1.0 - (bin(i) - center).abs() / step;
                let half = size / 2;
                let first = (0..half).find(|&i| weight(i) > 0.0).unwrap_or(half);
                let mut weights: Vec<f32> = (first..half).map(weight).take_while(|w| *w > 0.0).collect();
                let sum: f32 = weights.iter().sum();
                weights.iter_mut().for_each(|w| *w /= sum);
                (first, weights)
            })
            .collect();
        let turn = |i: usize| -2.0 * PI * i as f32 / size as f32;
        Self {
            rate,
            waiting: VecDeque::new(),
            skip: 0,
            frame: 0,
            window,
            // Sound of full strength spread evenly over 8 kHz measures 1 in every band.
            scale: 8000.0 / (power * rate as f32),
            bands,
            twiddles: (0..size / 2).map(|i| [turn(i).cos(), turn(i).sin()]).collect(),
            fft: vec![[0.0; 2]; size],
            voice: -7.0,
        }
    }

    pub fn push(&mut self, sample: f32) {
        if self.skip > 0 {
            self.skip -= 1;
        } else {
            self.waiting.push_back(if sample.is_finite() { sample.clamp(-4.0, 4.0) } else { 0.0 });
        }
    }

    /// Measures the next frame, once there is enough sound for it.
    pub fn next(&mut self) -> Option<[f32; FEATURES]> {
        if self.waiting.len() < self.window.len() {
            return None;
        }
        self.fft.fill([0.0; 2]);
        let mut power = 0.0;
        // In bit-reversed order, as the FFT wants it.
        let shift = usize::BITS - self.fft.len().trailing_zeros();
        for (i, (sample, weight)) in self.waiting.iter().zip(&self.window).enumerate() {
            let value = sample * weight;
            power += value * value;
            self.fft[i.reverse_bits() >> shift][0] = value;
        }
        fft(&mut self.fft, &self.twiddles);

        let start = |frame: u64| (frame as f64 * self.rate / FRAMES_PER_SECOND).round() as u64;
        let hop = (start(self.frame + 1) - start(self.frame)) as usize;
        self.frame += 1;
        self.skip = hop.saturating_sub(self.waiting.len());
        self.waiting.drain(..hop.min(self.waiting.len()));

        let loudness = (power * self.scale * self.rate as f32 / 8000.0 + NOTHING).ln();
        self.voice = if loudness > self.voice {
            self.voice + (loudness - self.voice) * 0.3
        } else {
            (self.voice - 0.002).max(loudness)
        };
        let voice = self.voice.max(QUIETEST_VOICE);
        let mut features = [(loudness - voice) / 4.0; FEATURES];
        for (feature, (first, weights)) in features.iter_mut().zip(&self.bands) {
            let power = |bin: &[f32; 2]| bin[0] * bin[0] + bin[1] * bin[1];
            let sum: f32 = self.fft[*first..].iter().zip(weights).map(|(bin, w)| power(bin) * w).sum();
            *feature = ((sum * self.scale + NOTHING).ln() - voice) / 4.0;
        }
        Some(features)
    }
}

/// In-place FFT of values in bit-reversed order.
fn fft(values: &mut [[f32; 2]], twiddles: &[[f32; 2]]) {
    let mut half = 1;
    while half < values.len() {
        let stride = twiddles.len() / half;
        for block in values.chunks_exact_mut(half * 2) {
            let (low, high) = block.split_at_mut(half);
            for ((a, b), [c, s]) in low.iter_mut().zip(high).zip(twiddles.iter().step_by(stride)) {
                let turned = [b[0] * c - b[1] * s, b[0] * s + b[1] * c];
                *b = [a[0] - turned[0], a[1] - turned[1]];
                *a = [a[0] + turned[0], a[1] + turned[1]];
            }
        }
        half *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_shows_up_in_its_band_at_every_rate() {
        for rate in [16000, 22050, 44100, 48000] {
            let mut listener = Listener::new(rate);
            let mut last = None;
            for i in 0..rate {
                listener.push((i as f32 * 1000.0 * 2.0 * PI / rate as f32).sin() * 0.1);
                last = listener.next().or(last);
            }
            let bands = &last.unwrap()[..BANDS];
            let loudest = (0..BANDS).max_by(|a, b| bands[*a].total_cmp(&bands[*b])).unwrap();
            assert_eq!(loudest, 7, "at {rate}");
            assert_eq!(listener.frame, 98, "at {rate}");
        }
    }
}
