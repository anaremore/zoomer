//! What the player does, in the small whole numbers that the rules work with.
//!
//! A round can only be played again from its record if the record holds exactly what
//! the rules got. So everything is rounded first, and nothing is lost by saving it.
//!
//! The wheel gets 13 bits: 4095 steps to either side. A G29 reports 65536 steps over
//! 900 degrees, 0.0137 degrees each. With full lock at 110 degrees, as it comes, a step
//! here is two of those, so rounding is off by one step of the wheel's own sensor at most.
//! Set to all of its 450 degrees it is off by 0.055 degrees, still far less than a hand
//! can hold still. Each bit more would add 1.7 kB to a record of 4 minutes.
//!
//! The pedals get 6 bits, so they are off by 0.8% at most, where a foot does well to hit
//! 5%. The 8 bits of their sensors mostly flicker, which took up half of every record.

use crate::Input;

/// Steps of the wheel to either side.
const STEER: f32 = 4095.0;
const PEDAL: f32 = 63.0;
/// Of walking, each way.
const WALK: f32 = 127.0;

/// `Input`, as it is saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pressed {
    pub steer: i16,
    pub throttle: u8,
    pub brake: u8,
    pub walk: (i8, i8),
    /// See `BUTTONS`.
    pub buttons: u16,
}

/// Held for as long as the player holds them, and then those that last a single step.
pub(crate) const BUTTONS: u32 = 11;
const HELD: u16 = (1 << 7) - 1;

impl Pressed {
    pub fn of(input: &Input) -> Self {
        // Anything that is no number becomes zero.
        let round = |v: f32, steps: f32| (v.clamp(-1.0, 1.0) * steps).round();
        let buttons = [
            input.boost,
            input.lob,
            input.handbrake,
            input.manual,
            input.raw_steering,
            input.run,
            input.fix,
            input.shift_up,
            input.shift_down,
            input.door,
            input.jump,
        ];
        Self {
            steer: round(input.steer, STEER) as i16,
            throttle: round(input.throttle, PEDAL) as u8,
            brake: round(input.brake, PEDAL) as u8,
            walk: (round(input.walk.0, WALK) as i8, round(input.walk.1, WALK) as i8),
            buttons: buttons.iter().enumerate().map(|(i, on)| u16::from(*on) << i).sum(),
        }
    }

    pub fn input(self) -> Input {
        let on = |i: u32| self.buttons & (1 << i) != 0;
        Input {
            steer: f32::from(self.steer) / STEER,
            throttle: f32::from(self.throttle) / PEDAL,
            brake: f32::from(self.brake) / PEDAL,
            walk: (f32::from(self.walk.0) / WALK, f32::from(self.walk.1) / WALK),
            boost: on(0),
            lob: on(1),
            handbrake: on(2),
            manual: on(3),
            raw_steering: on(4),
            run: on(5),
            fix: on(6),
            shift_up: on(7),
            shift_down: on(8),
            door: on(9),
            jump: on(10),
        }
    }

    /// One step later: gear changes and the like are over.
    pub fn held(self) -> Self {
        Self { buttons: self.buttons & HELD, ..self }
    }

    /// Whether this is something `of` can give.
    pub fn is_sound(self) -> bool {
        self.steer.unsigned_abs() <= STEER as u16
            && self.throttle.max(self.brake) <= PEDAL as u8
            && self.walk.0 != i8::MIN
            && self.walk.1 != i8::MIN
            && self.buttons < 1 << BUTTONS
    }

    /// Whether anybody ever wants to get out of the car.
    pub fn door(self) -> bool {
        self.buttons & (1 << 9) != 0
    }
}

impl Input {
    /// As the rules see it. Rounding twice changes nothing.
    pub fn rounded(self) -> Self {
        Pressed::of(&self).input()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_twice_changes_nothing() {
        for i in -4095..=4095_i16 {
            let p = Pressed {
                steer: i,
                throttle: i as u8 & 63,
                brake: (i >> 5) as u8 & 63,
                walk: ((i % 128) as i8, (i / 33) as i8),
                buttons: i.unsigned_abs() % (1 << BUTTONS),
            };
            assert!(p.is_sound());
            assert_eq!(Pressed::of(&p.input()), p);
        }
    }

    #[test]
    fn the_ends_and_the_middle_are_exact_and_nonsense_is_harmless() {
        for v in [-1.0, 0.0, 1.0] {
            assert_eq!(Input { steer: v, ..Input::default() }.rounded().steer, v);
        }
        let odd = Input { steer: f32::NAN, throttle: f32::INFINITY, brake: -3.0, ..Input::default() }.rounded();
        assert_eq!((odd.steer, odd.throttle, odd.brake), (0.0, 1.0, 0.0));
    }

    #[test]
    fn as_fine_as_the_wheel_itself() {
        let (sensor, usual) = (900.0 / 65_536.0, 110.0 / STEER);
        assert!(usual / 2.0 < sensor, "{usual} {sensor}");
    }
}
