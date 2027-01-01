//! What the player does, in the small whole numbers that the rules work with.
//!
//! A round can only be played again from its record if the record holds exactly what
//! the rules got. So everything is rounded first, and nothing is lost by saving it.
//!
//! The wheel gets 13 bits: 4095 steps to either side. A G29 reports 65536 steps over
//! 900 degrees, 0.0137 degrees each. With full lock at 180 degrees, as it comes, a step
//! here is three of those, so rounding is off by 0.022 degrees at most.
//! Set to all of its 450 degrees it is off by 0.055 degrees, still far less than a hand
//! can hold still. Each bit more would add 1.7 kB to a record of 4 minutes.
//!
//! The pedals get 6 bits, so they are off by 0.8% at most, where a foot does well to hit
//! 5%. The 8 bits of their sensors mostly flicker, which took up half of every record.

use crate::{Help, Input, exact::Exact};

/// Steps of the wheel to either side.
const STEER: f32 = 4095.0;
const PEDAL: f32 = 63.0;
/// Of walking, each way.
const WALK: f32 = 127.0;

/// On a bike, the share of `walk` ahead and back that only moves the weight. Beyond it a wheel comes up.
pub const LEANS: f32 = 0.5;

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

/// How many there are.
pub(crate) const BUTTONS: u32 = 15;
/// Those that last a single step.
const ONCE: u16 = 0b1111 << 7 | 1 << 14;
/// Which help there is in slides. Never both.
const HELPS: [(u16, Help); 2] = [(1 << 11, Help::Relaxed), (1 << 12, Help::Sim)];
/// A wheel that the front wheels follow exactly, together with `Help::Relaxed`. The game never asks for both.
const RAW_AND_RELAXED: u16 = 1 << 4 | 1 << 11;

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
            input.help == Help::Relaxed,
            input.help == Help::Sim,
            input.trick,
            input.punch,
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
            trick: on(13),
            punch: on(14),
            help: HELPS.into_iter().find(|h| self.buttons & h.0 != 0).map_or(Help::Normal, |h| h.1),
        }
    }

    /// One step later: gear changes and the like are over.
    pub fn held(self) -> Self {
        Self { buttons: self.buttons & !ONCE, ..self }
    }

    /// Whether this is something `of` can give, of what the game asks for.
    pub fn is_sound(self) -> bool {
        self.steer.unsigned_abs() <= STEER as u16
            && self.throttle.max(self.brake) <= PEDAL as u8
            && self.walk.0 != i8::MIN
            && self.walk.1 != i8::MIN
            && self.buttons < 1 << BUTTONS
            && HELPS.iter().any(|h| self.buttons & h.0 == 0)
            && self.buttons & RAW_AND_RELAXED != RAW_AND_RELAXED
    }

    /// Whether anybody ever wants to get out of the car.
    pub fn door(self) -> bool {
        self.buttons & (1 << 9) != 0
    }
}

impl Input {
    /// How far the rider of a bike pulls back to lift a wheel, or pushes ahead below zero. Up to `LEANS` they only move
    /// their weight. The button is simpler and goes first.
    pub(crate) fn leans(&self) -> f32 {
        let far = (self.walk.1.abs().min(1.0) - LEANS).max(0.0) / (1.0 - LEANS);
        if self.trick || far == 0.0 { 0.0 } else { -far * self.walk.1.sign() }
    }

    /// Where the rider of a bike wants their weight: to the right and ahead. Lifting a wheel takes all of it that there is.
    pub(crate) fn weight(&self) -> (f32, f32) {
        let ahead = if self.trick { 0.0 } else { (self.walk.1 / LEANS).clamp(-1.0, 1.0) };
        (self.walk.0.clamp(-1.0, 1.0), ahead)
    }

    /// As the rules see it. Rounding twice changes nothing.
    pub fn rounded(self) -> Self {
        Pressed::of(&self).input()
    }
}
