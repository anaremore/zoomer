//! What the two motors of a gamepad do: a hum that follows the drive, and jolts on top.

use std::time::{Duration, Instant};

use crate::Command;

/// The motors stop by themselves this long after the last word from here.
pub const LASTS: Duration = Duration::from_millis(150);
/// Often enough to never run out, and rarely enough for a wireless one.
const AGAIN: Duration = Duration::from_millis(60);
const SOONEST: Duration = Duration::from_millis(16);

#[derive(Default)]
pub struct Rumble {
    kick_id: u32,
    /// How big the last jolt was, and when.
    kick: Option<(f32, Instant)>,
    told: Option<([f32; 2], Instant)>,
}

/// A tap is over in a tenth of a second, a crash takes almost half of one.
fn jolt(size: f32, age: f32) -> [f32; 2] {
    let left = (1.0 - age / (0.1 + 0.35 * size)).max(0.0);
    [size * left.sqrt(), 0.6 * size * left]
}

impl Rumble {
    /// What to tell the motors, if there is anything new to say.
    pub fn step(&mut self, command: &Command, quiet: bool, now: Instant) -> Option<[f32; 2]> {
        let strength = if quiet { 0.0 } else { command.rumble.clamp(0.0, 1.0) };
        if command.kick_id != self.kick_id {
            self.kick_id = command.kick_id;
            self.kick = Some((command.kick.clamp(0.0, 1.0), now));
        }
        if strength == 0.0 {
            // Nothing left over for when it comes back.
            self.kick = None;
        }
        let kick = self.kick.map_or([0.0; 2], |(size, at)| jolt(size, (now - at).as_secs_f32()));
        let motors = [0, 1].map(|i| kick[i].max(command.hum[i]).clamp(0.0, 1.0) * strength);

        let still = motors == [0.0; 2];
        if let Some((told, at)) = self.told {
            let changed = (0..2).any(|i| (told[i] - motors[i]).abs() > 0.03) || still && told != motors;
            let age = now - at;
            if age < SOONEST || !changed && (still || age < AGAIN) {
                return None;
            }
        } else if still {
            return None;
        }
        self.told = Some((motors, now));
        Some(motors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs it like the wheel's thread does, for so many milliseconds.
    fn run(r: &mut Rumble, c: &Command, quiet: bool, from: Instant, ms: u64) -> Vec<(u64, [f32; 2])> {
        (0..ms).step_by(2).filter_map(|t| Some((t, r.step(c, quiet, from + Duration::from_millis(t))?))).collect()
    }

    #[test]
    fn a_hum_is_kept_up_and_ends_at_once() {
        let (mut r, t) = (Rumble::default(), Instant::now());
        let mut c = Command { rumble: 0.5, hum: [0.4, 0.2], ..Command::default() };
        let told = run(&mut r, &c, false, t, 1000);
        assert!(told.iter().all(|m| m.1 == [0.2, 0.1]), "{told:?}");
        assert!(told.windows(2).all(|w| w[1].0 - w[0].0 < LASTS.as_millis() as u64 / 2));
        assert!(told.len() < 20, "a wireless gamepad can't take {} a second", told.len());
        c.hum = [0.0; 2];
        assert_eq!(run(&mut r, &c, false, t + Duration::from_secs(1), 500), [(0, [0.0; 2])]);
    }

    #[test]
    fn a_big_jolt_is_stronger_and_longer_than_a_tap() {
        let shake = |kick: f32| {
            let mut r = Rumble::default();
            let c = Command { rumble: 1.0, kick_id: 1, kick, ..Command::default() };
            let told = run(&mut r, &c, false, Instant::now(), 1000);
            assert_eq!(told.last().unwrap().1, [0.0; 2]);
            (told[0].1[0], told.last().unwrap().0)
        };
        let ((tap, short), (crash, long)) = (shake(0.2), shake(1.0));
        assert!(crash > 0.9 && tap < 0.25 && short < 200 && (350..500).contains(&long), "{short} {long}");
    }

    #[test]
    fn it_is_still_when_turned_off_or_when_the_game_hangs() {
        let c = Command { rumble: 1.0, hum: [1.0; 2], kick_id: 1, kick: 1.0, ..Command::default() };
        let (mut r, t) = (Rumble::default(), Instant::now());
        assert!(run(&mut r, &c, true, t, 500).is_empty());
        assert!(run(&mut r, &Command { rumble: 0.0, ..c }, false, t, 500).is_empty());
        // An old jolt doesn't wait for it to come back.
        let told = run(&mut r, &Command { hum: [0.0; 2], ..c }, false, t, 500);
        assert!(told.is_empty(), "{told:?}");
        // Whatever was going on ends when the game goes silent.
        run(&mut r, &c, false, t + Duration::from_secs(1), 100);
        assert_eq!(run(&mut r, &c, true, t + Duration::from_secs(2), 500), [(0, [0.0; 2])]);
    }
}
