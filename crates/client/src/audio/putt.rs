//! What things sound like at Putt Palace: the ball, the cup, what it gets for that, and the small surprises.
//! `caddie.rs` says when, and `green.rs` has everything that goes on for longer.
//!
//! All tunes are in E, like the fanfares elsewhere, so that two of them never clash.

use super::{
    dsp::{Noise, lerp, smoothstep},
    shots::{Shot, noise, scale, tone, warm},
};

/// What a ball knocks against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    /// The low walls.
    Board,
    /// Those as high as a house, and the edge of a step.
    Brick,
    Tunnel,
    Blade,
    Die,
    Gate,
    Pencil,
    Car,
}

// ---------------------------------------------------------------- The ball

/// A car hits a ball on felt, at `speed` m/s. A tap below 10 km/h or so, a proper stroke in the middle, and beyond 40 the
/// kind that people on the next hole duck for.
pub fn stroke(speed: f32) -> Shot {
    let p = smoothstep(0.2, 15.0, speed).sqrt();
    let firm = smoothstep(1.5, 6.0, speed);
    let hard = smoothstep(6.0, 14.0, speed);
    Shot::new([
        warm(lerp(0.17, 0.50, p), lerp(540.0, 330.0, p), lerp(0.020, 0.055, p)).slide(lerp(330.0, 128.0, p), 0.025),
        tone(lerp(0.12, 0.85, p), lerp(205.0, 118.0, p), lerp(0.030, 0.13, p)).slide(lerp(130.0, 47.0, p), 0.035),
        // The felt gives a little.
        noise(lerp(0.09, 0.30, p), lerp(480.0, 900.0, p), 0.7, lerp(0.016, 0.026, p)),
        // The click of a hard ball, once it is meant.
        tone(0.20 * firm, 1720.0, 0.011).attack(0.0008),
        noise(0.34 * firm * lerp(0.5, 1.0, hard), 2500.0, 0.8, 0.007),
        // And a crack, a boom and the air behind it.
        noise(0.55 * hard, 1300.0, 0.6, 0.030),
        tone(0.24 * hard, 60.0, 0.24).at(0.015).attack(0.012),
        noise(0.20 * hard, 1500.0, 0.9, 0.16).slide(320.0, 0.2).at(0.03).attack(0.04),
    ])
    .important(lerp(0.05, 0.45, p))
    .placed(0.0, lerp(0.95, 0.80, p))
}

/// A ball knocks against something, meeting it at `speed` m/s.
pub fn knock(stuff: Stuff, speed: f32) -> Shot {
    let p = (speed / 16.0).clamp(0.04, 1.0).sqrt();
    let shot = match stuff {
        Stuff::Board => Shot::new([
            warm(0.42 * p, 470.0, 0.032).slide(345.0, 0.02),
            tone(0.17 * p, 805.0, 0.040),
            tone(0.30 * p, 185.0, 0.045).slide(118.0, 0.03),
            noise(0.34 * p, 1500.0, 0.8, 0.011),
        ]),
        Stuff::Brick => Shot::new([
            warm(0.40 * p, 300.0, 0.026).slide(172.0, 0.02),
            tone(0.42 * p, 142.0, 0.055).slide(82.0, 0.03),
            noise(0.40 * p, 760.0, 0.7, 0.020),
            noise(0.14 * p, 3300.0, 1.2, 0.030).at(0.006),
        ]),
        // It is a long way to the other end in there.
        Stuff::Tunnel => Shot::new([
            warm(0.38 * p, 260.0, 0.075).slide(205.0, 0.04),
            tone(0.22 * p, 412.0, 0.13),
            noise(0.28 * p, 640.0, 1.6, 0.045),
            warm(0.15 * p, 236.0, 0.06).at(0.085),
            noise(0.10 * p, 560.0, 2.0, 0.05).at(0.085),
            warm(0.07 * p, 228.0, 0.06).at(0.17),
        ]),
        // Wood, and then its cloth flaps.
        Stuff::Blade => Shot::new([
            warm(0.48 * p, 360.0, 0.050).slide(215.0, 0.03),
            tone(0.32 * p, 150.0, 0.07).slide(92.0, 0.04),
            noise(0.50 * p, 980.0, 0.7, 0.024),
            noise(0.20 * p, 620.0, 1.1, 0.024).at(0.075).attack(0.01),
            noise(0.14 * p, 560.0, 1.1, 0.024).at(0.140).attack(0.01),
            noise(0.09 * p, 510.0, 1.1, 0.024).at(0.200).attack(0.01),
            tone(0.12 * p, 233.0, 0.16).slide(196.0, 0.12).at(0.01),
        ]),
        // Hollow, and as large as a car.
        Stuff::Die => Shot::new([
            warm(0.42 * p, 338.0, 0.060).slide(290.0, 0.03),
            tone(0.20 * p, 917.0, 0.032),
            tone(0.28 * p, 168.0, 0.07).slide(120.0, 0.04),
            noise(0.32 * p, 1900.0, 1.0, 0.012),
        ]),
        Stuff::Gate => Shot::new([
            tone(0.17 * p, 523.0, 0.23),
            tone(0.12 * p, 1187.0, 0.17),
            tone(0.07 * p, 1931.0, 0.10),
            warm(0.32 * p, 240.0, 0.05).slide(150.0, 0.03),
            noise(0.36 * p, 2100.0, 0.8, 0.014),
            noise(0.12 * p, 3100.0, 2.0, 0.030).at(0.055),
        ]),
        Stuff::Pencil => Shot::new([
            warm(0.38 * p, 640.0, 0.028).slide(520.0, 0.02),
            tone(0.18 * p, 1240.0, 0.026),
            tone(0.28 * p, 210.0, 0.05).slide(130.0, 0.03),
            noise(0.32 * p, 1700.0, 0.9, 0.010),
        ]),
        Stuff::Car => Shot::new([
            warm(0.36 * p, 250.0, 0.055).slide(130.0, 0.03),
            tone(0.12 * p, 417.0, 0.12),
            tone(0.07 * p, 683.0, 0.09),
            noise(0.32 * p, 1200.0, 0.8, 0.022),
        ]),
    };
    shot.placed(0.0, 0.85)
}

/// Two balls meet: ivory on ivory, only larger.
pub fn clack(speed: f32) -> Shot {
    let p = (speed / 12.0).clamp(0.05, 1.0).sqrt();
    Shot::new([
        tone(0.42 * p, 1980.0, 0.013).slide(1850.0, 0.01).attack(0.0006),
        tone(0.24 * p, 3130.0, 0.008).attack(0.0006),
        warm(0.32 * p, 720.0, 0.022).slide(560.0, 0.015),
        noise(0.36 * p, 3600.0, 0.8, 0.0045),
        tone(0.34 * p, 190.0, 0.040).slide(120.0, 0.03),
    ])
    .important(0.15)
}

/// Off the end of a ramp.
pub fn launch(speed: f32) -> Shot {
    let p = smoothstep(2.0, 14.0, speed);
    Shot::new([
        noise(0.20 * p, 480.0, 0.9, 0.13).slide(1500.0, 0.18).attack(0.06),
        tone(0.045 * p, 330.0, 0.13).slide(560.0, 0.16).attack(0.05),
    ])
}

/// And back on the felt, coming down at `speed` m/s.
pub fn land(speed: f32) -> Shot {
    let p = (speed / 9.0).clamp(0.05, 1.0).sqrt();
    Shot::new([
        tone(0.55 * p, 135.0, 0.075).slide(62.0, 0.035),
        warm(0.20 * p, 310.0, 0.030).slide(170.0, 0.02),
        noise(0.32 * p, 460.0, 0.7, 0.032),
    ])
}

// ---------------------------------------------------------------- The cup

// A ball that drops in is the one sound that everybody is here for. Where the rules let it fall and bounce, each of
// these is one thing that happens to it. `cup` is all of it at once, for when they only say that it is in.

/// Onto the rim, at `speed` m/s.
pub fn lip(speed: f32) -> Shot {
    let p = (speed / 8.0).clamp(0.10, 1.0).sqrt();
    Shot::new([warm(0.34 * p, 640.0, 0.022).slide(520.0, 0.02), tone(0.12 * p, 1290.0, 0.030), noise(0.22 * p, 1900.0, 0.9, 0.008)]).important(0.1)
}

/// Down on the bottom, and all of the pipe with it.
pub fn bottom(speed: f32) -> Shot {
    let p = (speed / 7.0).clamp(0.03, 1.0).sqrt();
    Shot::new([
        tone(0.68 * p, 152.0, 0.12).slide(78.0, 0.045),
        warm(0.36 * p, 236.0, 0.16).slide(222.0, 0.1),
        tone(0.17 * p, 473.0, 0.20),
        noise(0.42 * p, 820.0, 0.7, 0.026),
        noise(0.16 * p, 2600.0, 0.9, 0.010),
    ])
    .important(0.5 * p)
}

/// Against the side of the cup from inside: hollow wood with a hard edge. One side is a little higher than the other.
pub fn side(speed: f32, high: bool) -> Shot {
    let p = (speed / 5.0).clamp(0.02, 1.0).sqrt();
    let up = if high { 1.13 } else { 1.0 };
    Shot::new([
        warm(0.62 * p, 565.0 * up, 0.032).slide(505.0 * up, 0.02),
        tone(0.15 * p, 1420.0 * up, 0.016),
        tone(0.16 * p, 236.0, 0.06),
        noise(0.50 * p, 1750.0 * up, 1.0, 0.0085),
    ])
    .important(0.15 * p)
}

/// Over the lip, onto the bottom, and then from side to side, faster and faster, until it lies still. Never the same way
/// twice.
pub fn cup(rng: &mut Noise) -> [Shot; 7] {
    let (mut at, mut gap, mut hard) = (0.22, rng.range(0.088, 0.104), 3.2);
    let falls = [lip(3.0), bottom(6.5).later(0.112)];
    std::array::from_fn(|k| {
        if let Some(shot) = falls.get(k) {
            return *shot;
        }
        let shot = side(hard, k % 2 == 0).vary(rng, 0.03).later(at);
        at += gap;
        gap *= rng.range(0.76, 0.83);
        hard *= 0.62;
        shot
    })
}

/// Round the rim and out again. Everybody saw it.
pub fn so_close() -> Shot {
    let voice = |amp, f: f32, at| warm(amp, f, 0.20).slide(f * 0.80, 0.26).at(at).attack(0.07);
    Shot::new([
        voice(0.050, 311.1, 0.04), voice(0.045, 246.9, 0.0), voice(0.040, 392.0, 0.07), voice(0.030, 207.7, 0.02),
        noise(0.040, 820.0, 2.0, 0.20).slide(560.0, 0.25).attack(0.08),
    ])
    .later(0.10)
}

/// A golf cart goes into the cup, nose first: a barrel full of spoons, and then its spring.
pub fn stuck(speed: f32) -> [Shot; 2] {
    let p = (speed / 7.0).clamp(0.45, 1.0).sqrt();
    let boing = |amp: f32, f: f32| warm(amp * p, f, 0.26).slide(f * 0.62, 0.30).at(0.13).attack(0.006);
    [
        Shot::new([
            tone(0.80 * p, 128.0, 0.19).slide(58.0, 0.05),
            warm(0.40 * p, 212.0, 0.20).slide(196.0, 0.1),
            tone(0.16 * p, 437.0, 0.24),
            noise(0.62 * p, 640.0, 0.7, 0.055),
            noise(0.24 * p, 2300.0, 0.8, 0.022),
            tone(0.12 * p, 1130.0, 0.09).at(0.012),
        ])
        .important(0.45),
        Shot::new([
            boing(0.17, 392.0), boing(0.10, 797.0), boing(0.05, 1190.0),
            // Something small has come off and goes round.
            tone(0.080 * p, 1870.0, 0.035).at(0.34), tone(0.070 * p, 2110.0, 0.035).at(0.47), tone(0.055 * p, 1930.0, 0.035).at(0.57),
            tone(0.045 * p, 2110.0, 0.035).at(0.64), tone(0.035 * p, 1930.0, 0.035).at(0.69),
        ])
        .important(0.0),
    ]
}

/// And it is lifted out of there again, with a pop at the end.
pub fn lifted(rng: &mut Noise) -> [Shot; 2] {
    let f = rng.range(0.92, 1.08);
    [
        Shot::new(std::array::from_fn::<_, 8, _>(|k| {
            let (k, up) = (k as f32, 1.0 + 0.085 * k as f32);
            warm(0.13, 255.0 * f * up, 0.020).slide(300.0 * f * up, 0.025).at(k * 0.055 - k * k * 0.0016).attack(0.005)
        })),
        Shot::new([
            noise(0.05, 900.0 * f, 5.0, 0.12).slide(1500.0 * f, 0.2).attack(0.10),
            tone(0.28, 210.0, 0.050).slide(590.0, 0.05).at(0.40).attack(0.005),
            noise(0.12, 760.0, 0.8, 0.020).at(0.40),
        ]),
    ]
}

/// Seconds from `cup` to the tune for it, when the rattle is over.
pub const AFTER: f32 = 0.66;

const E4: f32 = 329.63;
const FS4: f32 = 369.99;
const GS4: f32 = 415.30;
const B4: f32 = 493.88;
const E5: f32 = 659.26;
const GS5: f32 = 830.61;
const B5: f32 = 987.77;
const E6: f32 = 1318.51;

/// In one: trumpets, a drum and everything. `Park::cheer` has the crowd.
pub fn ace() -> [Shot; 4] {
    // Note, beginning, and how long it lasts.
    const TUNE: [(f32, f32, f32); 8] = [
        (B4, 0.00, 0.055), (B4, 0.13, 0.055), (B4, 0.26, 0.055), (E5, 0.39, 0.13), (GS5, 0.65, 0.085), (E5, 0.80, 0.075),
        (GS5, 0.93, 0.085), (B5, 1.08, 0.50),
    ];
    // Overtones come in a moment later, and that is what makes it brass.
    let brass = |amp: f32, up: f32, soft: f32| {
        Shot::new(TUNE.map(|(f, at, long)| tone(amp, f * up, long * (1.0 - soft * 0.25)).at(at).attack(0.012 + 0.014 * soft)))
    };
    let chord = |f, at, long| warm(0.095, f, long).at(at).attack(0.02);
    let drum = |amp, at| tone(amp, 118.0, 0.13).slide(82.4, 0.05).at(at);
    [
        Shot::new(TUNE.map(|(f, at, long)| warm(0.20, f, long).at(at).attack(0.012))).important(0.35),
        brass(0.100, 2.0, 0.5).important(0.0),
        brass(0.075, 3.0, 1.0).important(0.0),
        Shot::new([
            chord(E4, 0.39, 0.16), chord(GS4, 0.39, 0.16), chord(E4, 1.08, 0.55), chord(GS4, 1.08, 0.55), chord(E5, 1.08, 0.55),
            drum(0.34, 0.39), drum(0.46, 1.08),
            noise(0.17, 6200.0, 0.6, 0.42).at(1.08).attack(0.004),
        ])
        .important(0.3),
    ]
}

/// Under par by `n`: bells going up, and one step further for each.
pub fn under(n: u32) -> [Shot; 2] {
    let n = n.clamp(1, 3);
    const UP: [f32; 6] = [E5, GS5, B5, E6, 1661.22, 1975.53];
    let notes = n as usize + 3;
    let bells = |amp: f32, up: f32, decay: f32| {
        Shot::new(std::array::from_fn::<_, 6, _>(|k| {
            let last = k + 1 == notes;
            tone(if k < notes { amp } else { 0.0 }, UP[k] * up, if last { decay * 3.2 } else { decay }).at(k as f32 * 0.085).attack(0.003)
        }))
    };
    [
        bells(0.17, 1.0, 0.13).important(0.2),
        bells(0.045, 2.76, 0.04).important(0.0),
    ]
}

/// As it should be.
pub fn par() -> Shot {
    let pluck = |amp, f, at, long| warm(amp, f, long).at(at).attack(0.004);
    Shot::new([
        pluck(0.16, B4, 0.0, 0.10), pluck(0.16, GS4, 0.13, 0.30), pluck(0.16, E5, 0.13, 0.30), tone(0.05, GS5, 0.35).at(0.13).attack(0.006),
    ])
    .important(0.1)
}

/// Over par. It shrugs, and looks up again.
pub fn over() -> Shot {
    let pluck = |amp, f: f32, at, long| warm(amp, f, long).slide(f * 0.985, long).at(at).attack(0.006);
    Shot::new([
        pluck(0.15, B4, 0.0, 0.07), pluck(0.15, GS4, 0.12, 0.07), pluck(0.15, FS4, 0.24, 0.08), pluck(0.16, E4, 0.42, 0.20),
        tone(0.07, B4, 0.20).at(0.42).attack(0.01), tone(0.04, E5, 0.22).at(0.54).attack(0.01),
    ])
    .important(0.1)
}

/// Out of strokes or out of time: a trombone that isn't angry, only disappointed.
pub fn sad() -> [Shot; 3] {
    const TUNE: [(f32, f32, f32); 4] = [(233.08, 0.0, 0.11), (220.0, 0.31, 0.11), (207.65, 0.62, 0.11), (196.0, 0.93, 0.36)];
    // The last one sags. Overtones open after the note has begun: wah.
    let horn = |amp: f32, up: f32, attack: f32, long: f32| {
        TUNE.map(|(f, at, l)| {
            let sag = if at > 0.9 { 0.90 } else { 0.985 };
            warm(amp, f * up, l * long).slide(f * up * sag, l * 1.6).at(at).attack(attack)
        })
    };
    [
        Shot::new(horn(0.24, 1.0, 0.030, 1.0)).important(0.25),
        Shot::new(horn(0.11, 2.0, 0.080, 0.8)).important(0.0),
        Shot::new(horn(0.075, 3.0, 0.110, 0.6)).important(0.0),
    ]
}

// ---------------------------------------------------------------- Trouble

/// On the way down, for a ball or a car.
pub fn falling(car: bool) -> Shot {
    let low = if car { 0.62 } else { 1.0 };
    Shot::new([
        tone(0.15, 1650.0 * low, 0.20).slide(520.0 * low, 0.26).attack(0.03),
        tone(0.035, 3300.0 * low, 0.16).slide(1040.0 * low, 0.26).attack(0.04),
        noise(0.05, 1700.0 * low, 6.0, 0.18).slide(560.0 * low, 0.26).attack(0.03),
    ])
}

/// There is water in every pit.
pub fn splash(car: bool) -> Shot {
    let (much, low) = if car { (1.0, 0.72) } else { (0.62, 1.0) };
    let drop = |amp: f32, f: f32, at| tone(amp * much, f, 0.035).slide(f * 2.0, 0.05).at(at).attack(0.008);
    Shot::new([
        noise(0.62 * much, 780.0 * low, 0.5, 0.11).slide(2100.0 * low, 0.12).attack(0.010),
        noise(0.24 * much, 3500.0 * low, 0.7, 0.22).at(0.07).attack(0.05),
        tone(0.52 * much, 150.0 * low, 0.11).slide(56.0 * low, 0.05),
        drop(0.13, 470.0, 0.24), drop(0.11, 680.0, 0.35), drop(0.09, 560.0, 0.47), drop(0.06, 760.0, 0.62),
    ])
    .important(if car { 0.4 } else { 0.3 })
    .placed(0.0, 0.85)
}

/// Through water that is only ankle deep, a ball or a car, at `speed` m/s.
pub fn plash(car: bool, speed: f32) -> Shot {
    let p = (speed / 9.0).clamp(0.08, 1.0).sqrt() * if car { 1.0 } else { 0.75 };
    let low = if car { 0.75 } else { 1.0 };
    Shot::new([
        noise(0.32 * p, 900.0 * low, 0.6, 0.06).slide(1900.0 * low, 0.08).attack(0.012),
        noise(0.10 * p, 3400.0 * low, 0.8, 0.10).at(0.04).attack(0.03),
        tone(0.11 * p, 420.0 * low, 0.030).slide(800.0 * low, 0.04).at(0.09).attack(0.006),
        tone(0.08 * p, 590.0 * low, 0.028).slide(1100.0 * low, 0.04).at(0.17).attack(0.006),
    ])
}

/// The ball is back where it was hit from.
pub fn back_again() -> Shot {
    Shot::new([
        tone(0.12, 420.0, 0.045).slide(760.0, 0.05).attack(0.006),
        tone(0.09, 630.0, 0.055).slide(990.0, 0.05).at(0.09).attack(0.006),
    ])
}

// ---------------------------------------------------------------- Things that move

/// An axle of wood that nobody has oiled: it sticks and slips. Different every time.
pub fn creak(rng: &mut Noise) -> Shot {
    let (f, step) = (rng.range(330.0, 450.0), rng.range(0.036, 0.052));
    let mut at = 0.0;
    Shot::new(std::array::from_fn::<_, 7, _>(|k| {
        let bow = 1.0 - ((k as f32 - 3.0) / 4.5).powi(2);
        let layer = warm(0.075 * bow, f * (1.0 + 0.055 * k as f32), 0.013).slide(f * (1.09 + 0.055 * k as f32), 0.02).at(at).attack(0.004);
        at += step * rng.range(0.8, 1.2) * (1.0 - 0.05 * k as f32);
        layer
    }))
}

/// The block has come to the end of its way.
pub fn tock() -> Shot {
    Shot::new([warm(0.15, 262.0, 0.035).slide(205.0, 0.03), tone(0.13, 118.0, 0.05).slide(84.0, 0.03), noise(0.08, 900.0, 0.9, 0.012)])
}

/// One tooth of the winch that lifts the gate.
pub fn ratchet() -> Shot {
    Shot::new([noise(0.095, 2300.0, 1.8, 0.0065), tone(0.045, 1310.0, 0.018), warm(0.05, 410.0, 0.012)])
}

/// It will move in a moment.
pub fn warn() -> Shot {
    Shot::new([tone(0.10, 1046.5, 0.05).attack(0.002), tone(0.03, 2888.0, 0.02)])
}

/// The gate is down, or up.
pub fn latch(down: bool) -> Shot {
    let p = if down { 1.0 } else { 0.45 };
    Shot::new([
        tone(0.40 * p, 112.0, 0.09).slide(60.0, 0.04),
        noise(0.28 * p, 700.0, 0.7, 0.030),
        tone(0.075 * p, 523.0, 0.18),
        tone(0.050 * p, 1187.0, 0.12),
        noise(0.09 * p, 2800.0, 1.6, 0.035).at(0.05),
    ])
}

// ---------------------------------------------------------------- The round

/// The bell on the counter: next, please.
pub fn bell() -> Shot {
    let ring = |amp: f32, at| [tone(amp, 1396.9, 0.34).at(at).attack(0.0015), tone(amp * 0.42, 3828.0, 0.11).at(at), tone(amp * 0.16, 7540.0, 0.035).at(at)];
    let ([a, b, c], [d, e, f]) = (ring(0.15, 0.0), ring(0.17, 0.19));
    Shot::new([a, b, c, d, e, f]).important(0.1)
}

/// A second less. The last three are higher.
pub fn hurry(left: u32) -> Shot {
    let f = if left <= 3 { 1174.7 } else if left % 2 == 0 { 880.0 } else { 740.0 };
    Shot::new([warm(if left <= 3 { 0.20 } else { 0.14 }, f, 0.028).attack(0.001), tone(0.05, f * 2.7, 0.012), noise(0.09, 2400.0, 1.2, 0.006)]).important(0.0)
}

/// A sheet of paper lands on the table.
pub fn paper() -> Shot {
    Shot::new([
        noise(0.17, 1700.0, 0.8, 0.055).slide(3400.0, 0.07).attack(0.035),
        noise(0.13, 900.0, 0.8, 0.022).at(0.12),
        tone(0.13, 150.0, 0.035).slide(95.0, 0.02).at(0.12),
    ])
}

/// The pencil writes down one more hole, `k` of them before.
pub fn scribble(k: usize) -> Shot {
    Shot::new([
        noise(0.12, 3300.0, 1.8, 0.012).attack(0.004),
        noise(0.09, 4200.0, 1.8, 0.014).at(0.030).attack(0.005),
        tone(0.065, scale(E5, k as u32), 0.055).at(0.012).attack(0.003),
    ])
}

/// The best card of the day.
pub fn winner() -> [Shot; 3] {
    const TUNE: [(f32, f32, f32); 7] = [
        (E5, 0.0, 0.07), (E5, 0.17, 0.05), (E5, 0.28, 0.05), (GS5, 0.40, 0.12), (B5, 0.62, 0.12), (GS5, 0.84, 0.07), (E6, 1.00, 0.55),
    ];
    let line = |amp: f32, up: f32, soft: f32| TUNE.map(|(f, at, long)| tone(amp, f * up, long * (1.0 - 0.3 * soft)).at(at).attack(0.008 + 0.014 * soft));
    let chord = |amp, f, at, long| warm(amp, f, long).at(at).attack(0.015);
    [
        Shot::new(TUNE.map(|(f, at, long)| warm(0.17, f, long).at(at).attack(0.008))).important(0.3),
        Shot::new(line(0.07, 2.0, 1.0)).important(0.0),
        Shot::new([
            chord(0.10, E4, 0.40, 0.14), chord(0.10, B4, 0.40, 0.14), chord(0.10, GS4, 1.0, 0.55), chord(0.10, B4, 1.0, 0.55),
            chord(0.10, 164.81, 1.0, 0.45), tone(0.40, 118.0, 0.12).slide(82.4, 0.05).at(1.0), noise(0.13, 6200.0, 0.6, 0.35).at(1.0).attack(0.004),
        ])
        .important(0.0),
    ]
}

/// Somebody else had fewer. It was a nice day all the same.
pub fn well_played() -> Shot {
    let pluck = |f, at, long| warm(0.13, f, long).at(at).attack(0.006);
    Shot::new([
        pluck(GS4, 0.0, 0.10), pluck(B4, 0.16, 0.10), pluck(E5, 0.32, 0.12), pluck(B4, 0.50, 0.32), pluck(GS5, 0.50, 0.32), pluck(E4, 0.50, 0.36),
    ])
    .important(0.1)
}

// ---------------------------------------------------------------- The park

/// A gull says what it thinks, two to four times.
pub fn gull(rng: &mut Noise) -> [Shot; 2] {
    let (f, times) = (rng.range(960.0, 1180.0), 2 + (rng.range(0.0, 2.99) as usize));
    let mut at = 0.0;
    let cries: [(f32, f32, f32); 4] = std::array::from_fn(|k| {
        let cry = (at, if k < times { 1.0 - 0.17 * k as f32 } else { 0.0 }, f * rng.range(0.94, 1.05));
        at += rng.range(0.30, 0.42);
        cry
    });
    // Up quickly, and then it falls. The second voice makes it hoarse.
    [
        Shot::new::<8>(std::array::from_fn(|i| {
            let (at, amp, f) = cries[i / 2];
            if i % 2 == 0 {
                warm(0.060 * amp, f, 0.035).slide(f * 1.55, 0.04).at(at).attack(0.030)
            } else {
                warm(0.070 * amp, f * 1.52, 0.070).slide(f * 0.92, 0.13).at(at + 0.065).attack(0.035)
            }
        })),
        Shot::new(cries.map(|(at, amp, f)| noise(0.045 * amp, f * 2.6, 3.0, 0.07).slide(f * 1.9, 0.12).at(at + 0.04).attack(0.04))),
    ]
}

/// The coin over the bank spins up into the air.
pub fn coin() -> Shot {
    let ring = |amp: f32, f, at| tone(amp, f, 0.16).at(at).attack(0.002);
    Shot::new([
        ring(0.12, 1975.5, 0.0), ring(0.14, 2637.0, 0.075), tone(0.05, 5290.0, 0.09).at(0.075),
        ring(0.045, 2637.0, 0.26), ring(0.035, 2637.0, 0.40), ring(0.025, 2637.0, 0.52), noise(0.08, 5200.0, 1.4, 0.02),
    ])
}

/// The mouse has seen you.
pub fn mouse() -> Shot {
    let eek = |amp, f: f32, at| tone(amp, f, 0.035).slide(f * 1.35, 0.03).at(at).attack(0.008);
    Shot::new([eek(0.070, 1900.0, 0.0), eek(0.070, 2150.0, 0.11), eek(0.055, 2050.0, 0.20), noise(0.03, 4100.0, 3.0, 0.05).attack(0.01)])
}

/// Ten, nine, and two.
pub fn judges() -> Shot {
    let ding = |f, at| tone(0.12, f, 0.17).at(at).attack(0.002);
    Shot::new([
        ding(B5, 0.0), ding(E6, 0.22), tone(0.035, 3640.0, 0.05).at(0.22),
        // The third one has a horn of their own.
        warm(0.14, 155.6, 0.10).at(0.50).attack(0.012), warm(0.10, 164.8, 0.10).at(0.50).attack(0.012), noise(0.05, 700.0, 2.0, 0.09).at(0.50).attack(0.01),
    ])
}

/// Two eyebrows go up.
pub fn brows() -> Shot {
    Shot::new([tone(0.085, 520.0, 0.13).slide(1240.0, 0.12).attack(0.03), tone(0.025, 1040.0, 0.11).slide(2480.0, 0.12).attack(0.04)])
}

/// The volcano's two drummers.
pub fn drums(rng: &mut Noise) -> Shot {
    let low = rng.range(0.96, 1.05);
    let hit = |amp, f: f32, at| warm(amp, f * low, 0.060).slide(f * 0.86 * low, 0.04).at(at);
    Shot::new([
        hit(0.20, 196.0, 0.0), hit(0.15, 294.0, 0.14), hit(0.15, 294.0, 0.28), hit(0.20, 196.0, 0.42), hit(0.17, 247.0, 0.56),
        hit(0.22, 196.0, 0.70), noise(0.05, 5200.0, 1.0, 0.02).at(0.14), noise(0.05, 5200.0, 1.0, 0.02).at(0.42),
    ])
}

/// Three reels turn, and stop one after the other. Then it pays.
pub fn reels() -> [Shot; 2] {
    [
        Shot::new::<8>(std::array::from_fn(|k| noise(0.075, 2700.0, 1.8, 0.006).at(k as f32 * 0.068))),
        Shot::new([
            tone(0.12, E5, 0.09).at(0.58), tone(0.12, E5, 0.09).at(0.74), tone(0.12, B5, 0.20).at(0.90),
            tone(0.060, 2637.0, 0.10).at(1.05), tone(0.055, 2960.0, 0.10).at(1.13), tone(0.055, 2637.0, 0.10).at(1.20),
            tone(0.045, 3136.0, 0.12).at(1.29), noise(0.05, 5200.0, 1.2, 0.08).at(1.05).attack(0.03),
        ]),
    ]
}

/// The long lever of the slot machine comes down, and its spring winds up something.
pub fn lever() -> Shot {
    let tooth = |k: f32| noise(0.10, 1900.0 + 140.0 * k, 1.8, 0.007).at(0.05 + 0.034 * k);
    Shot::new([
        warm(0.12, 175.0, 0.07).slide(240.0, 0.10).attack(0.02),
        tooth(0.0), tooth(1.0), tooth(2.0),
        tone(0.30, 132.0, 0.08).slide(72.0, 0.04).at(0.19),
        warm(0.18, 318.0, 0.06).slide(236.0, 0.04).at(0.19),
        noise(0.22, 1150.0, 0.8, 0.026).at(0.19),
        tone(0.08, 743.0, 0.17).at(0.19),
    ])
}

/// A reel stops, the first, the second or the third. Each is higher, and everybody holds their breath.
pub fn stop(k: usize) -> Shot {
    let f = [E5, GS5, B5][k.min(2)];
    Shot::new([
        tone(0.34, 145.0, 0.06).slide(84.0, 0.03),
        noise(0.28, 1500.0, 0.9, 0.013),
        warm(0.15, f, 0.10).attack(0.003),
        tone(0.06, f * 2.76, 0.045).attack(0.002),
    ])
}

/// Two of three. Well.
pub fn near_miss() -> Shot {
    let voice = |amp, f: f32, at| warm(amp, f, 0.15).slide(f * 0.76, 0.24).at(at).attack(0.05);
    Shot::new([
        voice(0.075, 392.0, 0.0), voice(0.060, 311.1, 0.03), voice(0.040, 784.0, 0.02),
        warm(0.12, B4, 0.05).at(0.42).attack(0.004), warm(0.12, FS4, 0.05).at(0.54).attack(0.004), warm(0.13, E4, 0.13).at(0.66).attack(0.004),
    ])
}

/// All three the same: its bell goes off, and coins fall into the tray.
pub fn jackpot(rng: &mut Noise) -> [Shot; 4] {
    let mut at = 0.35;
    let bells = |amp: f32, up: f32, long: f32| std::array::from_fn::<_, 8, _>(|k| tone(amp, [GS5, E6][k % 2] * up, long).at(k as f32 * 0.105).attack(0.002));
    let mut coins = |amp: f32| {
        Shot::new(std::array::from_fn::<_, 8, _>(|k| {
            at += rng.range(0.055, 0.120);
            tone(amp * rng.range(0.6, 1.0), [2637.0, 3136.0, 2960.0, 3520.0][k % 4] * rng.range(0.97, 1.03), rng.range(0.03, 0.09)).at(at).attack(0.0015)
        }))
    };
    [Shot::new(bells(0.15, 1.0, 0.085)).important(0.15), Shot::new(bells(0.045, 2.76, 0.03)), coins(0.085), coins(0.070)]
}

/// Rubber, as every duck.
pub fn duck(rng: &mut Noise) -> Shot {
    let f = rng.range(0.92, 1.10);
    Shot::new([
        warm(0.17, 760.0 * f, 0.050).slide(1420.0 * f, 0.035).attack(0.010),
        tone(0.070, 1520.0 * f, 0.045).slide(2840.0 * f, 0.035).attack(0.012),
        noise(0.055, 1900.0 * f, 4.0, 0.040).attack(0.012),
        // It breathes in again.
        warm(0.11, 1290.0 * f, 0.055).slide(730.0 * f, 0.05).at(0.15).attack(0.014),
        tone(0.035, 2580.0 * f, 0.045).slide(1460.0 * f, 0.05).at(0.15).attack(0.016),
    ])
}

/// Two knights lower their putters.
pub fn lances() -> Shot {
    let steel = |amp, f, at| tone(amp, f, 0.15).at(at).attack(0.002);
    Shot::new([
        noise(0.11, 2600.0, 2.0, 0.07).slide(5200.0, 0.10).attack(0.04),
        steel(0.075, 1480.0, 0.10), steel(0.055, 2210.0, 0.10), steel(0.035, 3370.0, 0.10), noise(0.10, 1500.0, 1.0, 0.012).at(0.10), steel(0.04, 1610.0, 0.17),
    ])
}

/// Whoever swallowed the ball lets it out again.
pub fn burp(rng: &mut Noise) -> Shot {
    let f = rng.range(92.0, 108.0);
    Shot::new(std::array::from_fn::<_, 8, _>(|k| {
        let t = k as f32 / 7.0;
        let bow = 1.0 - (2.0 * t - 0.8).powi(2) * 0.6;
        warm(0.20 * bow, f * (1.75 - 0.5 * t), 0.020).slide(f * (1.2 - 0.3 * t), 0.02).at(0.036 * k as f32).attack(0.004)
    }))
}

/// The volcano clears its throat.
pub fn eruption() -> Shot {
    Shot::new([
        tone(0.34, 62.0, 0.26).slide(41.0, 0.15).attack(0.03),
        noise(0.26, 190.0, 0.7, 0.24).slide(110.0, 0.3).attack(0.03),
        noise(0.06, 1100.0, 0.7, 0.34).slide(2600.0, 0.3).at(0.08).attack(0.12),
    ])
}

/// Fireworks behind the palace.
pub fn rocket(rng: &mut Noise) -> Shot {
    let low = rng.range(0.85, 1.15);
    Shot::new([
        tone(0.26, 104.0 * low, 0.13).slide(46.0 * low, 0.05),
        noise(0.20, 420.0 * low, 0.6, 0.09).slide(180.0, 0.1),
        noise(0.045, 4700.0 * low, 1.2, 0.20).at(0.13).attack(0.06),
    ])
}
