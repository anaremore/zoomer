//! A small recurrent neural network that hears which sound is being spoken.
//! `tools/lipsync-training` makes its weights.

use crate::features::FEATURES;

const HIDDEN: usize = 96;
const CLASSES: usize = 11;
/// Frames of sound that the model hears after a moment before it judges it.
pub(crate) const DELAY: usize = 3;

/// How the mouth looks for each kind of sound, as weights for aa, ih, ou, ee
/// and oh. The order is that of `CLASSES` in `sounds.py`.
const SHAPES: [[f32; 5]; CLASSES] = [
    [0.0; 5],                    // silence
    [0.0; 5],                    // lips closed: p b m
    [0.0, 0.1, 0.05, 0.0, 0.0],  // teeth on lip: f v
    [0.05, 0.25, 0.0, 0.1, 0.0], // narrow: s t d n k
    [0.0, 0.05, 0.5, 0.0, 0.0],  // round: w sh r
    [0.3, 0.05, 0.05, 0.2, 0.0], // middle: the a in "about"
    [1.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.8, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.8, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.8, 0.0],
    [0.0, 0.0, 0.0, 0.0, 1.0],
];

static FILE: &[u8] = include_bytes!("model.bin");

/// Weights stored as one byte each, times a common scale.
#[derive(Debug, Clone, Copy)]
struct Weights {
    scale: f32,
    values: &'static [u8],
}

impl Weights {
    fn take(file: &mut &'static [u8], len: usize) -> Self {
        let (scale, rest) = file.split_first_chunk().expect("model.bin is complete");
        let (values, rest) = rest.split_at(len);
        *file = rest;
        Self { scale: f32::from_le_bytes(*scale), values }
    }

    fn at(self, i: usize) -> f32 {
        f32::from(self.values[i] as i8) * self.scale
    }

    /// Multiplies row `row` with a vector.
    fn dot(self, row: usize, vector: &[f32]) -> f32 {
        let weights = &self.values[row * vector.len()..][..vector.len()];
        let mut sums = [0.0; 8];
        for (w, v) in weights.chunks(8).zip(vector.chunks(8)) {
            for ((sum, w), v) in sums.iter_mut().zip(w).zip(v) {
                *sum += f32::from(*w as i8) * v;
            }
        }
        sums.iter().sum::<f32>() * self.scale
    }
}

/// The network and what it remembers of the sound so far.
#[derive(Debug, Clone)]
pub(crate) struct Model {
    /// Input, memory and their biases, each for reset, update and candidate.
    input: Weights,
    memory: Weights,
    input_bias: Weights,
    memory_bias: Weights,
    output: Weights,
    output_bias: Weights,
    state: [f32; HIDDEN],
}

impl Model {
    pub fn new() -> Self {
        let mut file = FILE;
        let mut take = |len| Weights::take(&mut file, len);
        Self {
            input: take(3 * HIDDEN * FEATURES),
            memory: take(3 * HIDDEN * HIDDEN),
            input_bias: take(3 * HIDDEN),
            memory_bias: take(3 * HIDDEN),
            output: take(CLASSES * HIDDEN),
            output_bias: take(CLASSES),
            state: [0.0; HIDDEN],
        }
    }

    /// Hears one frame and returns the mouth shape of the frame [`DELAY`] ago.
    pub fn hear(&mut self, features: &[f32; FEATURES]) -> [f32; 5] {
        let sigmoid = |x: f32| 1.0 / (1.0 + (-x).exp());
        let input = |row| self.input.dot(row, features) + self.input_bias.at(row);
        let memory = |row| self.memory.dot(row, &self.state) + self.memory_bias.at(row);
        let state = std::array::from_fn(|i| {
            let reset = sigmoid(input(i) + memory(i));
            let keep = sigmoid(input(HIDDEN + i) + memory(HIDDEN + i));
            let candidate = (input(2 * HIDDEN + i) + reset * memory(2 * HIDDEN + i)).tanh();
            candidate + (self.state[i] - candidate) * keep
        });
        self.state = state;

        let scores: [f32; CLASSES] =
            std::array::from_fn(|i| self.output.dot(i, &self.state) + self.output_bias.at(i));
        let highest = scores.iter().copied().fold(f32::MIN, f32::max);
        let chances = scores.map(|score| ((score - highest) * 1.5).exp());
        let sum: f32 = chances.iter().sum();
        let mut shape = [0.0; 5];
        for (chance, class) in chances.iter().zip(&SHAPES) {
            for (weight, part) in shape.iter_mut().zip(class) {
                *weight += part * chance / sum;
            }
        }
        shape
    }
}
