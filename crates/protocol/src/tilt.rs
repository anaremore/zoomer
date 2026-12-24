//! How a car is told to others that does more than lean on its springs: in the air, or on its side or roof. A bike only in the air.

use serde::{Deserialize, Serialize};

use crate::{cm, mrad};

/// Of its height, how it is tilted and how fast all of that changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tilt {
    pub y: i16,
    pub rise: i16,
    pub roll: i16,
    pub pitch: i16,
    pub rolling: i16,
    pub pitching: i16,
}

const G: f32 = 9.81;
/// Closer to the ground than this it is on it.
const ON: f32 = 0.05;

/// How far cars lean on their springs, more or less, for each m/s^2 to the right and ahead, and how far at most.
const LEANS: (f32, f32, f32) = (-0.0075, 0.0045, 0.09);

/// How a car leans that turns and speeds up like that, m/s^2.
pub(crate) fn leaning(right: f32, ahead: f32) -> (f32, f32) {
    ((right * LEANS.0).clamp(-LEANS.2, LEANS.2), (ahead * LEANS.1).clamp(-LEANS.2, LEANS.2))
}

impl Tilt {
    pub fn of(car: &sim::Car) -> Option<Self> {
        let b = Some(car.balance()).filter(|b| b.flying);
        let spins = b.map(|b| sim::Tilt { roll: b.lean, pitch: sim::wrap(b.pitch), rolling: 0.0, pitching: b.pitching });
        // How it leans follows from how it drives.
        let t = car.tumble.filter(|t| !t.is_calm() || car.fall.y.abs() > ON).map(|t| t.tilt).or(spins)?;
        Some(Self {
            y: cm(car.fall.y) as i16,
            rise: cm(car.fall.rise) as i16,
            roll: mrad(sim::wrap(t.roll)),
            pitch: mrad(t.pitch),
            rolling: mrad(t.rolling),
            pitching: mrad(t.pitching),
        })
    }

    pub fn tilt(&self) -> sim::Tilt {
        let rad = |v: i16| f32::from(v) / 1000.0;
        sim::Tilt { roll: rad(self.roll), pitch: rad(self.pitch), rolling: rad(self.rolling), pitching: rad(self.pitching) }
    }

    /// How high it is and how it lies some time later, above ground that is `floor` high there. A bike goes
    /// all the way `round`.
    pub fn ahead(&self, floor: f32, seconds: f32, round: bool) -> (f32, sim::Tilt) {
        let (y, rise) = (f32::from(self.y) / 100.0, f32::from(self.rise) / 100.0);
        let mut tilt = self.tilt();
        let later = y + rise * seconds - G / 2.0 * seconds * seconds;
        // What the ground does to it nobody can guess, so it turns less and less from there on.
        let turns = if later > floor + ON { seconds } else { seconds.min(0.06) };
        tilt.roll = sim::wrap(tilt.roll + tilt.rolling * turns);
        let pitch = tilt.pitch + tilt.pitching * turns;
        tilt.pitch = if round { sim::wrap(pitch) } else { pitch.clamp(-1.57, 1.57) };
        (later.max(floor), tilt)
    }
}
