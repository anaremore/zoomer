//! The giant keyboard on the stage of the musical. Every key sounds when somebody drives over it, and together they
//! play the can-can by Offenbach, which is from 1858 and belongs to everybody. How fast it goes is up to the driver,
//! and so is how high: low notes are on the left and high ones on the right.

use crate::audio::shots::{self, Shot};

/// Where the first one begins, how long each is, and how many there are.
pub const FIRST: f32 = 2560.0;
pub const LONG: f32 = 3.0;
pub const COUNT: i32 = 122;
/// Half as wide as the keyboard.
pub const WIDE: f32 = 3.55;

/// Nothing new, only the last note going on.
const O: i32 = i32::MIN;
/// The tune in semitones, one for every second key, four to a bar.
const TUNE: [i32; 61] = [
    0, O, O, O, 2, 5, 4, 2, 7, O, 7, O, 7, 9, 4, 5, 2, O, 2, O, 2, 5, 4, 2, 0, 12, 11, 9, 7, 5, 4, 2,
    0, O, O, O, 2, 5, 4, 2, 7, O, 7, O, 7, 9, 4, 5, 2, O, 2, O, 2, 5, 4, 2, 0, 7, 2, 4, 0,
];
/// Whether each bar goes with the other chord.
const TENSE: [bool; 16] =
    [false, true, false, false, true, true, false, true, false, true, false, false, true, true, true, false];

/// What a key sounds like for somebody this far right of the middle, so many seconds from now.
pub fn sound(key: i32, x: f32, wait: f32) -> Shot {
    let octave = if x < -1.2 { -12 } else if x > 1.2 { 12 } else { 0 };
    let step = key as usize / 2;
    let tense = TENSE[(step / 4).min(TENSE.len() - 1)];
    let tune = TUNE.get(step).copied().filter(|n| key % 2 == 0 && *n != O).map(|n| n + octave);
    let last = step >= TUNE.len() - 1;
    // A low note at the beginning of each half bar, and the rest of the chord in between.
    let low = (key % 4 == 0).then_some(if tense { -17 } else { -24 });
    let chord = (key % 4 != 0 || last).then_some(if tense { [-7, -1] } else { [-8, -5] });
    shots::keys(tune, low, chord, last, wait)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The last note of the tune is on the last keys, so whoever stays on them hears all of it.
    #[test]
    fn the_tune_fits_on_the_keys() {
        assert_eq!(COUNT as usize, TUNE.len() * 2);
        assert_eq!(TENSE.len(), TUNE.len().div_ceil(4));
    }
}
