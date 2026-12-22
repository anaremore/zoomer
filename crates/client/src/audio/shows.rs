//! What the hole explosions, the buddies and the bobble heads sound like.

use super::shots::{Shot, noise, tone, warm};

pub fn fuse() -> Shot {
    Shot::new([noise(0.16, 5200.0, 1.2, 0.10).attack(0.02), noise(0.10, 6800.0, 1.4, 0.07).at(0.09).attack(0.01)])
}

/// A rocket on its way up.
pub fn whistle() -> Shot {
    Shot::new([
        noise(0.24, 900.0, 0.8, 0.14).slide(3800.0, 0.22).attack(0.02),
        tone(0.085, 1150.0, 0.22).slide(2900.0, 0.30).attack(0.05),
        tone(0.03, 2320.0, 0.18).slide(5700.0, 0.30).attack(0.06),
    ])
}

pub fn boom() -> Shot {
    Shot::new([
        tone(0.52, 118.0, 0.16).slide(43.0, 0.06),
        noise(0.42, 620.0, 0.6, 0.07).slide(210.0, 0.08),
        noise(0.17, 2600.0, 0.8, 0.02),
        // It comes back from the hills.
        noise(0.09, 340.0, 0.7, 0.22).at(0.19).attack(0.03),
        noise(0.07, 5200.0, 1.0, 0.20).at(0.10).attack(0.05),
    ])
    .important(0.2)
}

pub fn big_boom() -> Shot {
    Shot::new([
        tone(0.85, 104.0, 0.34).slide(33.0, 0.09),
        warm(0.30, 220.0, 0.10).slide(70.0, 0.05),
        noise(0.62, 560.0, 0.6, 0.13).slide(160.0, 0.12),
        noise(0.24, 3000.0, 0.8, 0.03),
        noise(0.15, 300.0, 0.7, 0.42).at(0.24).attack(0.05),
        noise(0.11, 6000.0, 1.0, 0.45).at(0.14).attack(0.08),
    ])
    .important(0.5)
}

/// Sparks that go off by themselves.
pub fn crackle() -> Shot {
    let snap = |amp, freq, at| noise(amp, freq, 1.6, 0.011).at(at);
    Shot::new([
        snap(0.22, 4200.0, 0.00), snap(0.17, 5600.0, 0.055), snap(0.24, 3700.0, 0.085), snap(0.15, 6100.0, 0.15),
        snap(0.21, 4600.0, 0.19), snap(0.14, 5200.0, 0.27), snap(0.18, 3900.0, 0.31), snap(0.10, 6400.0, 0.40),
    ])
}

pub fn bubbling() -> Shot {
    let blub = |amp, freq: f32, at| tone(amp, freq, 0.045).slide(freq * 2.1, 0.06).at(at).attack(0.008);
    Shot::new([
        blub(0.24, 150.0, 0.00), blub(0.22, 210.0, 0.09), blub(0.26, 130.0, 0.16), blub(0.20, 260.0, 0.24),
        blub(0.26, 170.0, 0.31), blub(0.22, 310.0, 0.38),
        tone(0.34, 40.0, 0.25).slide(64.0, 0.3).attack(0.18),
        noise(0.17, 420.0, 0.7, 0.2).slide(1100.0, 0.3).attack(0.22),
    ])
    .important(0.1)
}

pub fn splash() -> Shot {
    Shot::new([
        noise(0.62, 900.0, 0.5, 0.12).slide(2400.0, 0.12).attack(0.012),
        noise(0.30, 3800.0, 0.7, 0.26).at(0.06).attack(0.05),
        tone(0.45, 132.0, 0.12).slide(52.0, 0.06),
        tone(0.13, 420.0, 0.04).slide(900.0, 0.05).at(0.20).attack(0.01),
        tone(0.11, 610.0, 0.035).slide(1300.0, 0.05).at(0.31).attack(0.01),
        tone(0.08, 520.0, 0.03).slide(1100.0, 0.05).at(0.40).attack(0.01),
    ])
    .important(0.3)
}

/// Something very big, very far down, in a very good mood.
pub fn groan() -> Shot {
    Shot::new([
        warm(0.40, 62.0, 0.30).slide(98.0, 0.18).attack(0.07),
        warm(0.26, 93.5, 0.28).slide(149.0, 0.18).attack(0.08),
        warm(0.13, 187.0, 0.24).slide(300.0, 0.18).attack(0.09),
        noise(0.12, 260.0, 2.2, 0.28).slide(520.0, 0.2).attack(0.08),
        tone(0.07, 420.0, 0.22).slide(640.0, 0.16).at(0.05).attack(0.10),
    ])
    .important(0.25)
}

pub fn swish() -> Shot {
    Shot::new([
        noise(0.36, 420.0, 0.8, 0.09).slide(1900.0, 0.14).attack(0.12),
        noise(0.12, 2600.0, 1.0, 0.06).at(0.08).attack(0.07),
    ])
}

/// The ball is made of rubber.
pub fn squeeze() -> Shot {
    Shot::new([
        warm(0.18, 480.0, 0.09).slide(1150.0, 0.10).attack(0.02),
        tone(0.08, 970.0, 0.08).slide(2300.0, 0.10).attack(0.03),
        warm(0.14, 1050.0, 0.05).slide(620.0, 0.05).at(0.17).attack(0.01),
        noise(0.08, 1700.0, 4.0, 0.08).attack(0.02),
    ])
}

pub fn slam() -> Shot {
    Shot::new([
        tone(0.80, 96.0, 0.24).slide(31.0, 0.07),
        noise(0.46, 300.0, 0.6, 0.11),
        noise(0.20, 1300.0, 0.7, 0.05),
        noise(0.14, 2900.0, 0.7, 0.38).at(0.09).attack(0.08),
    ])
    .important(0.45)
}

pub fn plop() -> Shot {
    Shot::new([tone(0.32, 240.0, 0.05).slide(760.0, 0.055).attack(0.006), noise(0.07, 1500.0, 1.2, 0.03).at(0.03)])
}

/// It wobbles, as they all do.
pub fn saucer() -> Shot {
    let sweep = |amp, from: f32, at| tone(amp, from, 0.09).slide(from * 1.5, 0.07).at(at).attack(0.05);
    Shot::new([
        sweep(0.17, 620.0, 0.00), sweep(0.17, 560.0, 0.15), sweep(0.16, 510.0, 0.30), sweep(0.15, 470.0, 0.45),
        sweep(0.13, 440.0, 0.60),
        noise(0.24, 2600.0, 0.7, 0.20).slide(500.0, 0.25).attack(0.14),
        warm(0.20, 74.0, 0.8).at(0.4).attack(0.3),
    ])
    .important(0.15)
}

pub fn beam() -> Shot {
    Shot::new([
        warm(0.17, 164.8, 0.50).attack(0.12),
        tone(0.12, 247.0, 0.50).slide(494.0, 0.6).attack(0.14),
        tone(0.10, 249.5, 0.50).slide(499.5, 0.6).attack(0.14),
        tone(0.05, 988.0, 0.42).slide(1976.0, 0.6).attack(0.20),
        noise(0.06, 3300.0, 2.4, 0.42).slide(5200.0, 0.5).attack(0.20),
    ])
    .important(0.0)
}

pub fn gulp() -> Shot {
    Shot::new([
        tone(0.55, 310.0, 0.07).slide(95.0, 0.05),
        warm(0.30, 130.0, 0.07).slide(270.0, 0.05).at(0.12).attack(0.01),
        noise(0.12, 700.0, 1.4, 0.03),
        // Excuse me.
        warm(0.20, 118.0, 0.12).slide(84.0, 0.10).at(0.30).attack(0.02),
        noise(0.10, 240.0, 3.0, 0.12).at(0.30).attack(0.02),
    ])
    .important(0.3)
}

/// Little words that nobody understands.
pub fn chatter() -> Shot {
    let word = |from: f32, to, at| warm(0.13, from, 0.035).slide(to, 0.035).at(at).attack(0.012);
    Shot::new([
        word(900.0, 1500.0, 0.0), word(1400.0, 800.0, 0.09), word(1000.0, 1750.0, 0.19), word(1650.0, 1200.0, 0.30),
        word(850.0, 1900.0, 0.40),
    ])
}

pub fn zoom() -> Shot {
    Shot::new([
        tone(0.24, 260.0, 0.20).slide(2900.0, 0.16).attack(0.03),
        warm(0.18, 130.0, 0.18).slide(1450.0, 0.16).attack(0.03),
        noise(0.44, 500.0, 0.7, 0.20).slide(4200.0, 0.15).attack(0.05),
        tone(0.38, 82.0, 0.16).slide(44.0, 0.06),
    ])
    .important(0.25)
}

pub fn twinkle() -> Shot {
    Shot::new([
        tone(0.12, 2093.0, 0.28).attack(0.004),
        tone(0.08, 3136.0, 0.24).at(0.06).attack(0.004),
        tone(0.05, 4186.0, 0.30).at(0.12).attack(0.004),
    ])
}

pub fn rumble() -> Shot {
    Shot::new([
        tone(0.55, 34.0, 0.26).slide(58.0, 0.35).attack(0.20),
        noise(0.42, 110.0, 0.7, 0.28).slide(300.0, 0.35).attack(0.20),
        noise(0.12, 2300.0, 1.8, 0.20).at(0.10).attack(0.14),
    ])
    .important(0.2)
}

pub fn gush() -> Shot {
    Shot::new([
        noise(0.55, 700.0, 0.5, 0.32).slide(1900.0, 0.25).attack(0.03),
        noise(0.16, 1500.0, 0.6, 1.10).at(0.15).attack(0.15),
        tone(0.55, 122.0, 0.20).slide(48.0, 0.08),
        tone(0.12, 1568.0, 0.25).at(0.03).attack(0.004),
    ])
    .important(0.35)
}

/// A handful of them. Each rings in two tones that don't quite fit, like metal.
pub fn coins() -> Shot {
    let ring = |amp, freq, at| tone(amp, freq, 0.075).at(at).attack(0.001);
    Shot::new([
        ring(0.12, 2637.0, 0.00), ring(0.06, 4390.0, 0.00), ring(0.11, 3136.0, 0.07), ring(0.05, 5270.0, 0.07),
        ring(0.12, 2349.0, 0.16), ring(0.10, 3520.0, 0.23), ring(0.09, 2794.0, 0.32), ring(0.07, 3951.0, 0.37),
    ])
}

pub fn big_coin() -> Shot {
    Shot::new([
        warm(0.20, 987.77, 0.10).attack(0.002),
        warm(0.23, 1318.5, 0.95).at(0.10).attack(0.002),
        tone(0.09, 2637.0, 0.70).at(0.10).attack(0.002),
        tone(0.05, 4434.0, 0.35).at(0.10).attack(0.002),
        noise(0.22, 500.0, 0.7, 0.10).slide(1500.0, 0.1).attack(0.03),
    ])
    .important(0.25)
}

/// Paid in full.
pub fn till() -> Shot {
    Shot::new([
        noise(0.24, 1900.0, 1.6, 0.016),
        noise(0.20, 1200.0, 1.4, 0.024).at(0.07),
        tone(0.17, 2217.5, 0.55).at(0.13).attack(0.001),
        tone(0.09, 3322.0, 0.45).at(0.13).attack(0.001),
        tone(0.13, 2217.5, 0.35).at(0.21).attack(0.001),
        noise(0.12, 420.0, 0.9, 0.05).at(0.17),
    ])
    .important(0.1)
}

/// A buddy comes back to the roof.
pub fn boing() -> Shot {
    Shot::new([
        warm(0.24, 150.0, 0.13).slide(420.0, 0.07).attack(0.004),
        tone(0.13, 300.0, 0.10).slide(840.0, 0.07).attack(0.004),
        tone(0.12, 520.0, 0.07).slide(300.0, 0.05).at(0.13).attack(0.01),
        tone(0.08, 330.0, 0.06).slide(560.0, 0.05).at(0.22).attack(0.01),
    ])
}

/// And leaves it.
pub fn wheee() -> Shot {
    Shot::new([
        warm(0.17, 760.0, 0.32).slide(1500.0, 0.16).attack(0.03),
        warm(0.14, 1450.0, 0.30).slide(520.0, 0.35).at(0.32).attack(0.05),
    ])
}

/// The little goat has seen it coming. Not loud: it is made of plastic.
pub fn scream() -> Shot {
    let cry = |amp, freq: f32, at| warm(amp, freq, 0.075).slide(freq * 0.93, 0.05).at(at).attack(0.016);
    Shot::new([
        cry(0.13, 560.0, 0.00), cry(0.14, 640.0, 0.10), cry(0.14, 655.0, 0.21), cry(0.13, 640.0, 0.32), cry(0.12, 610.0, 0.43),
        cry(0.10, 560.0, 0.54),
        noise(0.09, 1700.0, 2.6, 0.42).attack(0.05),
        noise(0.05, 3100.0, 2.8, 0.40).attack(0.06),
    ])
}

/// The dragon in the smoke. Not much larger than a dog, and it sounds like it wants to be.
pub fn growl() -> Shot {
    Shot::new([
        warm(0.26, 96.0, 0.34).slide(148.0, 0.16).attack(0.06),
        warm(0.15, 143.0, 0.30).slide(226.0, 0.16).attack(0.07),
        noise(0.20, 420.0, 1.6, 0.30).slide(900.0, 0.2).attack(0.08),
        noise(0.10, 2300.0, 1.2, 0.34).at(0.14).attack(0.10),
    ])
    .important(0.12)
}

/// One turn of a helicopter's blades, and its engine.
pub fn chop() -> Shot {
    Shot::new([
        tone(0.26, 92.0, 0.035).slide(54.0, 0.03).attack(0.006),
        noise(0.15, 520.0, 0.8, 0.030).slide(260.0, 0.03).attack(0.008),
        tone(0.022, 640.0, 0.09).attack(0.03),
    ])
}

/// Something heavy lands on its springs.
pub fn thud() -> Shot {
    Shot::new([
        tone(0.55, 104.0, 0.12).slide(44.0, 0.05),
        noise(0.26, 420.0, 0.7, 0.07),
        warm(0.07, 330.0, 0.05).slide(250.0, 0.05).at(0.05),
        warm(0.05, 290.0, 0.05).slide(360.0, 0.05).at(0.15),
    ])
    .important(0.15)
}

/// A whole cloud of wings.
pub fn flutter() -> Shot {
    let flap = |amp, freq, at| noise(amp, freq, 0.9, 0.024).at(at).attack(0.010);
    let squeak = |amp, freq: f32, at| tone(amp, freq, 0.022).slide(freq * 1.25, 0.02).at(at).attack(0.006);
    Shot::new([
        flap(0.16, 900.0, 0.00), flap(0.13, 1200.0, 0.06), flap(0.17, 800.0, 0.11), flap(0.13, 1300.0, 0.17),
        flap(0.16, 950.0, 0.23), flap(0.13, 1150.0, 0.30),
        squeak(0.040, 4300.0, 0.04), squeak(0.036, 4900.0, 0.20),
    ])
}

/// The lift on its way up.
pub fn hydraulics() -> Shot {
    Shot::new([
        warm(0.17, 82.0, 0.9).slide(136.0, 1.1).attack(0.10),
        tone(0.06, 246.0, 0.8).slide(408.0, 1.1).attack(0.14),
        noise(0.14, 3400.0, 0.9, 0.30).attack(0.02),
        noise(0.09, 2800.0, 0.9, 0.40).at(0.55).attack(0.05),
    ])
    .important(0.1)
}

/// Here they are.
pub fn tada() -> Shot {
    let note = |amp, freq, at, long| warm(amp, freq, long).at(at).attack(0.012);
    Shot::new([
        note(0.13, 392.0, 0.00, 0.06), note(0.11, 493.9, 0.00, 0.06), note(0.10, 587.3, 0.00, 0.06),
        note(0.15, 523.3, 0.15, 0.42), note(0.12, 659.3, 0.15, 0.42), note(0.11, 784.0, 0.15, 0.42),
        noise(0.08, 6200.0, 0.8, 0.30).at(0.15).attack(0.004),
    ])
    .important(0.1)
}

/// Something turns to gold.
pub fn midas() -> Shot {
    Shot::new([
        tone(0.090, 1568.0, 0.16).attack(0.003),
        tone(0.080, 2093.0, 0.18).at(0.05).attack(0.003),
        tone(0.070, 2637.0, 0.26).at(0.10).attack(0.003),
        tone(0.030, 5274.0, 0.24).at(0.10).attack(0.003),
    ])
}
