//! What the tables and machines of the casino sound like. Coins and the till are in `shows`.

use sim::{Road, casino::{BAR, FRONT, TAKEN, machine}, meet};

use super::{dsp::Noise, shots::{Shot, noise, scale, tone, warm}};

/// What a meet sounds like from `ear` with nobody of us doing anything: how many talk around there, and now and then
/// somebody of the house at a machine. `right` is where that is, seen from there.
pub fn around(road: Road, ear: (f32, f32), right: (f32, f32), wait: &mut f32, dt: f32, rng: &mut Noise) -> (f32, Vec<Shot>) {
    let far = |x: f32, s: f32| ((x - ear.0).powi(2) + (s - ear.1).powi(2)).sqrt();
    let near = |away: f32, half: f32| 1.0 / (1.0 + (away / half).powi(2));
    if road != Road::Casino {
        // They stand in front of the mall.
        return (0.45 * near((meet::TO - ear.1).max(0.0), 14.0), Vec::new());
    }
    let inside = near((FRONT - ear.1).max(0.0), 7.0);
    let murmur = inside * (0.35 + 0.35 * near(far(BAR.x, BAR.s), 9.0));
    *wait -= dt;
    if *wait > 0.0 {
        return (murmur, Vec::new());
    }
    *wait = rng.range(1.6, 4.2);
    let (x, s, _) = machine(TAKEN[(rng.range(0.0, TAKEN.len() as f32) as usize).min(TAKEN.len() - 1)]);
    let away = far(x, s);
    let loud = 0.30 * inside * near(away, 9.0);
    if loud < 0.02 {
        return (murmur, Vec::new());
    }
    let side = (((x - ear.0) * right.0 + (s - ear.1) * right.1) / (away + 4.0) * 0.8).clamp(-0.8, 0.8);
    let mut all = vec![pull(), stop(0).later(1.0), stop(1).later(1.35), stop(2).later(1.7)];
    if rng.range(0.0, 1.0) < 0.12 {
        all.push(golden().later(2.0));
    }
    (murmur, all.into_iter().map(|shot| shot.vary(rng, 0.03).placed(side, loud).aside()).collect())
}

/// A gear lever that is thrown over and comes back, and reels that begin to run.
pub fn pull() -> Shot {
    Shot::new([
        noise(0.20, 1900.0, 1.4, 0.014),
        tone(0.22, 190.0, 0.05).slide(120.0, 0.04),
        noise(0.24, 1300.0, 1.2, 0.020).at(0.17),
        tone(0.24, 150.0, 0.06).slide(92.0, 0.04).at(0.17),
        noise(0.045, 900.0, 1.8, 0.75).slide(2200.0, 0.5).at(0.20).attack(0.15),
        tone(0.030, 220.0, 0.7).slide(330.0, 0.5).at(0.20).attack(0.12),
    ])
}

/// The same in a car that would rather not: two low notes, and it goes.
pub fn purrs() -> Shot {
    Shot::new([
        warm(0.20, 65.4, 0.30).attack(0.05), warm(0.20, 98.0, 0.85).at(0.24).attack(0.06),
        tone(0.12, 130.8, 0.06).slide(98.0, 0.05), noise(0.14, 700.0, 1.2, 0.03).at(0.10),
        noise(0.030, 620.0, 1.6, 0.9).slide(1200.0, 0.7).at(0.24).attack(0.2),
    ])
}

/// Dollah is hit, softly.
pub fn putt() -> Shot {
    Shot::new([tone(0.24, 620.0, 0.035).slide(480.0, 0.03), noise(0.14, 1500.0, 1.4, 0.012), warm(0.10, 155.0, 0.06)])
}

/// And not softly.
pub fn drive() -> Shot {
    Shot::new([
        noise(0.34, 3000.0, 0.8, 0.018), tone(0.26, 1500.0, 0.03).slide(900.0, 0.02), tone(0.18, 210.0, 0.07).slide(120.0, 0.05),
        noise(0.12, 900.0, 0.9, 0.40).slide(2600.0, 0.30).at(0.03).attack(0.05),
    ])
}

/// A round stone on a road, for as long as he rolls. Only in its second half one hears where to.
pub fn rolls(up: bool) -> Shot {
    let knock = |at: f32| noise(0.06, 330.0, 1.6, 0.02).at(at);
    Shot::new([
        noise(0.17, 240.0, 1.1, 0.60).attack(0.08), warm(0.07, 62.0, 0.55).attack(0.08),
        noise(0.15, 240.0, 1.1, 0.65).slide(if up { 420.0 } else { 130.0 }, 0.6).at(0.55).attack(0.08),
        warm(0.08, 62.0, 0.6).slide(if up { 98.0 } else { 41.0 }, 0.6).at(0.55).attack(0.08),
        knock(0.24), knock(0.58), knock(0.92), knock(1.22),
    ])
}

/// The first, second or third reel catches.
pub fn stop(reel: usize) -> Shot {
    let up = [1.0, 1.125, 1.26][reel % 3];
    Shot::new([
        noise(0.22, 1500.0 * up, 1.2, 0.016),
        tone(0.24, 165.0 * up, 0.05).slide(105.0 * up, 0.04),
        tone(0.07, 990.0 * up, 0.11).at(0.004),
    ])
}

/// The horn of a golf cart that has never had anything to celebrate.
pub fn honks() -> Shot {
    let honk = |f: f32, at: f32, long: f32| warm(0.13, f, long).at(at).attack(0.008);
    Shot::new([
        honk(466.2, 0.15, 0.07), honk(587.3, 0.15, 0.07), honk(466.2, 0.32, 0.07), honk(587.3, 0.32, 0.07),
        honk(466.2, 0.55, 0.24), honk(587.3, 0.55, 0.24), noise(0.07, 2600.0, 1.0, 0.5).at(0.9).attack(0.1),
    ])
}

/// A small truck with a lot to pull.
pub fn tows() -> Shot {
    Shot::new([
        warm(0.14, 74.0, 0.55).slide(96.0, 0.6).attack(0.08),
        warm(0.12, 82.0, 0.45).slide(104.0, 0.5).at(0.6).attack(0.05),
        tone(0.06, 1320.0, 0.05).at(0.30), tone(0.06, 1320.0, 0.05).at(0.52), tone(0.06, 1320.0, 0.05).at(0.74),
        noise(0.08, 2300.0, 2.0, 0.03).at(0.34),
    ])
}

/// Three flags: something is going on down there.
pub fn opens() -> Shot {
    let pluck = |f: f32, at: f32| warm(0.17, f, 0.10).at(at);
    Shot::new([
        pluck(220.0, 0.0), pluck(261.6, 0.13), pluck(311.1, 0.26), pluck(370.0, 0.39), pluck(440.0, 0.58),
        noise(0.10, 3800.0, 1.4, 0.02).at(0.13), noise(0.10, 3800.0, 1.4, 0.02).at(0.39), tone(0.09, 880.0, 0.30).at(0.58),
    ])
}

/// The smallest diesel in the world, and then its shovel in the sand.
pub fn digs() -> Shot {
    let chug = |at: f32| warm(0.17, 92.0, 0.035).slide(74.0, 0.03).at(at);
    Shot::new([
        chug(0.0), chug(0.13), chug(0.26), chug(0.39), chug(0.52),
        noise(0.24, 2400.0, 0.7, 0.16).at(0.66).attack(0.04),
        noise(0.22, 1900.0, 0.7, 0.16).at(0.92).attack(0.04),
        tone(0.10, 1250.0, 0.05).at(1.18),
    ])
}

/// A trombone the size of a golf ball is sorry for you.
pub fn boot() -> Shot {
    Shot::new([
        warm(0.22, 311.1, 0.14).slide(294.0, 0.12).attack(0.02),
        warm(0.22, 293.7, 0.14).slide(277.0, 0.12).at(0.26).attack(0.02),
        warm(0.24, 277.2, 0.50).slide(233.0, 0.45).at(0.52).attack(0.03),
        noise(0.03, 900.0, 1.5, 0.3).at(0.52).attack(0.05),
    ])
}

/// The golden ball.
pub fn golden() -> Shot {
    let up = |f: f32, at: f32| tone(0.14, f, 0.26).at(at);
    Shot::new([up(784.0, 0.0), up(987.8, 0.07), up(1174.7, 0.14), up(1568.0, 0.21), up(2349.3, 0.30), noise(0.05, 7000.0, 1.0, 0.25).at(0.2)])
}

/// A card over the felt.
pub fn card() -> Shot {
    Shot::new([noise(0.13, 3100.0, 0.8, 0.055).slide(4600.0, 0.06).attack(0.012), noise(0.12, 1500.0, 1.2, 0.010).at(0.13), tone(0.05, 210.0, 0.02).at(0.13)])
}

/// A few chips on top of each other.
pub fn chips() -> Shot {
    let click = |f: f32, at: f32, amp: f32| tone(amp, f, 0.022).at(at);
    Shot::new([
        click(2850.0, 0.0, 0.12), click(3300.0, 0.045, 0.10), click(2620.0, 0.080, 0.08), click(3050.0, 0.125, 0.05),
        noise(0.10, 4200.0, 1.6, 0.009), noise(0.08, 4700.0, 1.6, 0.009).at(0.045), noise(0.06, 4000.0, 1.6, 0.009).at(0.080),
    ])
}

/// Two soft knocks of a bell: it is on you. For those who talk with their friends and don't look.
pub fn your_turn() -> Shot {
    let bell = |step: u32, at: f32| warm(0.11, scale(523.25, step), 0.16).attack(0.004).at(at);
    Shot::new([bell(1, 0.0), bell(3, 0.11)])
}

/// Three steps up the scale. A round at a table is no jackpot.
pub fn won() -> Shot {
    let note = |step: u32, at: f32| warm(0.12, scale(523.25, step), 0.22).attack(0.004).at(at);
    Shot::new([note(0, 0.0), note(2, 0.09), note(5, 0.18)])
}

/// A hand laid flat on the cloth. Nobody is laughed at.
pub fn lost() -> Shot {
    Shot::new([tone(0.16, 130.8, 0.10).attack(0.006), noise(0.05, 700.0, 0.9, 0.03)])
}
