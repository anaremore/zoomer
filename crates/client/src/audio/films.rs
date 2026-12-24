//! What the films at the drive-in sound like: an old projector, one piano, and whatever was in the cupboard.

use super::shots::{Layer, Shot, noise, tone, warm};

fn notes<const N: usize>(amp: f32, long: f32, all: [(f32, f32); N]) -> Shot {
    Shot::new(all.map(|(f, at)| warm(amp, f, long).at(at)))
}

fn twice(a: Layer, b: Layer) -> Shot {
    Shot::new([a, b])
}

pub fn ragtime() -> Shot {
    notes(0.10, 0.20, [(261.6, 0.0), (523.3, 0.16), (392.0, 0.32), (659.3, 0.48), (523.3, 0.72), (784.0, 0.96), (659.3, 1.20), (1046.5, 1.44)])
}
pub fn pluck() -> Shot {
    notes(0.16, 0.12, [(130.8, 0.0), (164.8, 0.3), (196.0, 0.6), (155.6, 0.9)])
}
pub fn tick() -> Shot {
    twice(tone(0.12, 1900.0, 0.018), tone(0.12, 1400.0, 0.018).at(0.5))
}
pub fn slide_up() -> Shot {
    Shot::new([tone(0.10, 420.0, 0.9).slide(1500.0, 0.9).attack(0.05)])
}
pub fn slide_down() -> Shot {
    Shot::new([tone(0.10, 1500.0, 0.9).slide(380.0, 0.9).attack(0.05)])
}
pub fn plonk() -> Shot {
    twice(warm(0.22, 98.0, 0.7), warm(0.12, 196.0, 0.4))
}
pub fn roll() -> Shot {
    Shot::new(std::array::from_fn::<_, 8, _>(|i| noise(0.05 + i as f32 * 0.012, 2400.0, 0.8, 0.07).at(i as f32 * 0.17)))
}
pub fn tock() -> Shot {
    twice(tone(0.30, 820.0, 0.03), noise(0.14, 1700.0, 1.4, 0.012))
}
pub fn boing() -> Shot {
    Shot::new([warm(0.20, 180.0, 0.5).slide(420.0, 0.35), warm(0.10, 360.0, 0.4).slide(820.0, 0.35).at(0.03)])
}
pub fn clunk() -> Shot {
    Shot::new([noise(0.25, 700.0, 1.5, 0.05), tone(0.18, 310.0, 0.12), tone(0.10, 733.0, 0.18).at(0.01)])
}
pub fn alarm() -> Shot {
    Shot::new(std::array::from_fn::<_, 5, _>(|i| warm(0.13, if i % 2 == 0 { 415.3 } else { 349.2 }, 0.22).at(i as f32 * 0.36).attack(0.01)))
}
pub fn trombone() -> Shot {
    Shot::new([warm(0.17, 233.1, 0.25).at(0.0).attack(0.03), warm(0.17, 220.0, 0.25).at(0.38).attack(0.03), warm(0.17, 207.7, 0.25).at(0.76).attack(0.03), warm(0.18, 196.0, 0.8).slide(174.0, 0.8).at(1.14).attack(0.03)])
}
pub fn chimes() -> Shot {
    Shot::new([tone(0.12, 523.3, 0.7), tone(0.12, 659.3, 0.7).at(0.32), tone(0.13, 784.0, 1.1).at(0.64)])
}
pub fn beeps() -> Shot {
    Shot::new(std::array::from_fn::<_, 5, _>(|i| tone(0.08, 980.0, 0.12).at(i as f32 * 0.62).attack(0.01)))
}
pub fn bonk() -> Shot {
    twice(warm(0.24, 170.0, 0.10).slide(110.0, 0.08), noise(0.12, 900.0, 1.2, 0.03))
}
pub fn ding() -> Shot {
    twice(tone(0.15, 1568.0, 0.7), tone(0.06, 3136.0, 0.4))
}
pub fn chirp() -> Shot {
    twice(noise(0.12, 2100.0, 3.5, 0.28).attack(0.03), tone(0.04, 1250.0, 0.25).slide(900.0, 0.25))
}
pub fn screech() -> Shot {
    twice(noise(0.12, 1800.0, 4.0, 0.7).attack(0.08), tone(0.035, 1120.0, 0.7).slide(930.0, 0.6).attack(0.05))
}
pub fn clatter() -> Shot {
    Shot::new(std::array::from_fn::<_, 7, _>(|i| tone(0.15 - i as f32 * 0.017, [830.0, 1240.0, 990.0][i % 3], 0.06).at([0.0, 0.11, 0.2, 0.36, 0.55, 0.8, 1.1][i])))
}
pub fn pop() -> Shot {
    twice(tone(0.24, 300.0, 0.05).slide(760.0, 0.05), noise(0.10, 2600.0, 1.0, 0.012))
}
pub fn stamp() -> Shot {
    twice(warm(0.40, 84.0, 0.16).slide(52.0, 0.12), noise(0.30, 420.0, 0.8, 0.06))
}
/// Few people, with gloves on.
pub fn polite() -> Shot {
    Shot::new(std::array::from_fn::<_, 8, _>(|i| noise(0.07, 1300.0 + (i * 5 % 7) as f32 * 90.0, 1.3, 0.025).at(i as f32 * 0.19 + (i * 3 % 4) as f32 * 0.03)))
}
pub fn theremin() -> Shot {
    Shot::new([tone(0.09, 440.0, 0.8).slide(880.0, 0.7).attack(0.2), tone(0.09, 880.0, 0.7).slide(622.0, 0.6).at(0.8).attack(0.1), tone(0.09, 622.0, 1.2).slide(932.0, 1.0).at(1.5).attack(0.1), warm(0.10, 77.8, 1.0).at(1.5)])
}
pub fn hum() -> Shot {
    Shot::new(std::array::from_fn::<_, 4, _>(|i| warm(0.09, 110.0, 0.4).slide(146.0, 0.3).at(i as f32 * 0.65).attack(0.15)))
}
pub fn beam() -> Shot {
    twice(tone(0.07, 260.0, 2.6).slide(1040.0, 2.6).attack(0.2), tone(0.05, 264.0, 2.6).slide(1062.0, 2.6).attack(0.2))
}
pub fn bleeps() -> Shot {
    Shot::new(std::array::from_fn::<_, 8, _>(|i| tone(0.06, [1046.5, 1568.0, 1318.5, 2093.0, 1174.7][i * 3 % 5], 0.05).at(i as f32 * 0.21)))
}
pub fn buzzer() -> Shot {
    twice(warm(0.18, 116.5, 0.35).attack(0.01), warm(0.18, 110.0, 0.6).at(0.45).attack(0.01))
}
pub fn poof() -> Shot {
    twice(noise(0.30, 900.0, 0.5, 0.35), warm(0.24, 90.0, 0.12))
}
pub fn whoosh() -> Shot {
    Shot::new([noise(0.20, 600.0, 1.0, 0.8).slide(3200.0, 0.8).attack(0.25)])
}
pub fn walking() -> Shot {
    notes(0.17, 0.22, [(82.4, 0.0), (98.0, 0.42), (110.0, 0.84), (116.5, 1.26)])
}
pub fn keys() -> Shot {
    Shot::new(std::array::from_fn::<_, 6, _>(|i| tone(0.05, 2900.0 + (i * 7 % 5) as f32 * 420.0, 0.05).at(i as f32 * 0.09)))
}
pub fn growl() -> Shot {
    Shot::new([warm(0.22, 58.0, 0.5).slide(96.0, 0.5).attack(0.05), warm(0.18, 96.0, 0.9).slide(62.0, 0.8).at(0.5), noise(0.08, 300.0, 0.8, 0.9).attack(0.1)])
}
pub fn drums() -> Shot {
    Shot::new([noise(0.09, 6200.0, 0.8, 0.05), noise(0.06, 6200.0, 0.8, 0.03).at(0.27), noise(0.09, 6200.0, 0.8, 0.05).at(0.4), warm(0.20, 82.4, 0.12), warm(0.18, 98.0, 0.12).at(0.4), noise(0.09, 6200.0, 0.8, 0.05).at(0.8), warm(0.18, 110.0, 0.12).at(0.8), warm(0.18, 123.5, 0.12).at(1.2)])
}
pub fn cymbal() -> Shot {
    twice(noise(0.13, 6800.0, 0.6, 1.3).attack(0.5), warm(0.12, 146.8, 1.0).attack(0.1))
}
/// The whole engine of it, heard from far away.
pub fn putter() -> Shot {
    Shot::new(std::array::from_fn::<_, 8, _>(|i| warm(0.09, 105.0, 0.03).at(i as f32 * 0.28)))
}
pub fn till() -> Shot {
    Shot::new([noise(0.12, 3400.0, 1.5, 0.03), tone(0.12, 2093.0, 0.6).at(0.12), tone(0.08, 2637.0, 0.6).at(0.14)])
}
pub fn fanfare() -> Shot {
    Shot::new([warm(0.13, 392.0, 0.13).attack(0.01), warm(0.13, 392.0, 0.10).at(0.2).attack(0.01), warm(0.13, 523.3, 0.25).at(0.36).attack(0.01), warm(0.13, 659.3, 0.25).at(0.66).attack(0.01), warm(0.13, 784.0, 0.9).at(0.96).attack(0.02), warm(0.09, 523.3, 0.9).at(0.96).attack(0.02)])
}
pub fn crack() -> Shot {
    Shot::new([noise(0.40, 1900.0, 0.9, 0.03), tone(0.25, 540.0, 0.05), noise(0.08, 900.0, 0.9, 0.9).at(0.35).attack(0.3)])
}
pub fn propeller() -> Shot {
    twice(warm(0.10, 92.0, 1.6).slide(74.0, 1.5).attack(0.4), warm(0.08, 95.0, 1.6).slide(76.0, 1.5).attack(0.4))
}
pub fn music_box() -> Shot {
    Shot::new([tone(0.09, 1046.5, 0.3), tone(0.09, 1318.5, 0.3).at(0.24), tone(0.09, 1568.0, 0.3).at(0.48), tone(0.09, 1318.5, 0.3).at(0.72), tone(0.09, 2093.0, 0.6).at(0.96)])
}
pub fn boop() -> Shot {
    Shot::new([tone(0.14, 880.0, 0.12).attack(0.005)])
}
pub fn marimba() -> Shot {
    const TUNE: [f32; 7] = [392.0, 523.3, 659.3, 523.3, 784.0, 659.3, 1046.5];
    Shot::new(std::array::from_fn::<_, 7, _>(|i| tone(0.13, TUNE[i], 0.14).at(i as f32 * 0.2)))
}
pub fn march() -> Shot {
    Shot::new([warm(0.15, 130.8, 0.12), tone(0.10, 1700.0, 0.02).at(0.33), warm(0.15, 98.0, 0.12).at(0.67), tone(0.10, 1700.0, 0.02).at(1.0), warm(0.15, 130.8, 0.12).at(1.33), tone(0.10, 1500.0, 0.02).at(1.5), tone(0.10, 1700.0, 0.02).at(1.67)])
}
/// All of the lot likes it.
pub fn stars() -> Shot {
    Shot::new([tone(0.13, 784.0, 0.4), tone(0.13, 987.8, 0.4).at(0.10), tone(0.13, 1174.7, 0.4).at(0.20), tone(0.14, 1568.0, 0.8).at(0.30), noise(0.07, 6500.0, 0.8, 0.5).at(0.30)])
}
