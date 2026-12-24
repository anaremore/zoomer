//! What golf balls sound like that leave a roof, and what they hit out there.

use super::shots::{Shot, noise, tone, warm};

pub fn crack() -> Shot {
    Shot::new([noise(0.30, 3400.0, 1.1, 0.02), tone(0.26, 1450.0, 0.04), noise(0.10, 900.0, 0.7, 0.22).slide(2600.0, 0.2).attack(0.05)])
}
/// A golden ring on a landing pad.
pub fn chime() -> Shot {
    Shot::new([tone(0.14, 1046.5, 0.6), tone(0.12, 1568.0, 0.7).at(0.09)])
}
/// A tank full of water, or empty: nobody has looked since 1964.
pub fn bong() -> Shot {
    Shot::new([warm(0.42, 131.0, 1.5), tone(0.16, 311.0, 1.0), tone(0.08, 523.0, 0.6), noise(0.16, 700.0, 1.2, 0.04)])
}
pub fn bell() -> Shot {
    Shot::new([tone(0.16, 1864.0, 0.6), tone(0.16, 1864.0, 0.9).at(0.16), tone(0.05, 3729.0, 0.4)])
}
pub fn fanfare() -> Shot {
    Shot::new([warm(0.15, 392.0, 0.14).attack(0.02), warm(0.15, 523.3, 0.14).at(0.14).attack(0.02), warm(0.17, 659.3, 0.6).at(0.28).attack(0.02), warm(0.10, 784.0, 0.6).at(0.28).attack(0.02)])
}
pub fn splash() -> Shot {
    Shot::new([tone(0.30, 210.0, 0.10).slide(620.0, 0.09), noise(0.30, 1500.0, 0.6, 0.5).at(0.04).attack(0.02), noise(0.09, 1300.0, 1.3, 0.03).at(0.9), noise(0.09, 1450.0, 1.3, 0.03).at(1.1), noise(0.08, 1250.0, 1.3, 0.03).at(1.28), noise(0.07, 1400.0, 1.3, 0.03).at(1.5)])
}
/// Somebody else's roof.
pub fn tock() -> Shot {
    Shot::new([tone(0.16, 640.0, 0.04), tone(0.10, 610.0, 0.04).at(0.26), tone(0.05, 600.0, 0.03).at(0.43)])
}
/// Twelve floors down there is now somebody who has to go and look for their keys.
pub fn alarm() -> Shot {
    Shot::new(std::array::from_fn::<_, 6, _>(|i| tone(0.035, if i % 2 == 0 { 880.0 } else { 698.5 }, 0.2).at(0.1 + i as f32 * 0.25).attack(0.02)))
}
