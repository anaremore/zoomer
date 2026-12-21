//! Keyboard and wheel input, and what the wheel feels like in return.

use bevy::prelude::*;
use sim::{Input, Phase};
use wheel::{Command, Effect, Telemetry, Wheel, limiter::MAX_FORCE};

use crate::Game;

/// How far the real wheel turns for full steering.
const FULL_STEER_DEG: f32 = 110.0;
// Axis and button numbers for a G29.
const THROTTLE: usize = 1;
const BRAKE: usize = 2;
const RIGHT_PADDLE: usize = 4;
const LEFT_PADDLE: usize = 5;

#[derive(Resource)]
pub struct Controls {
    pub drive: Input,
    pub wheel: Telemetry,
    /// Fraction of full motor strength.
    pub strength: f32,
    pub swap_pedals: bool,
    /// Missing when taking pictures, so a second copy never grabs the wheel.
    link: Option<Wheel>,
}

impl Controls {
    pub fn new(use_wheel: bool) -> Self {
        Self {
            drive: Input::default(),
            wheel: Telemetry::default(),
            strength: 0.25,
            swap_pedals: false,
            link: use_wheel.then(Wheel::start),
        }
    }
}

pub fn read(keys: Res<ButtonInput<KeyCode>>, time: Res<Time<Real>>, mut c: ResMut<Controls>) {
    let c = &mut *c;
    if let Some(link) = &c.link {
        c.wheel = link.telemetry();
    }
    if keys.just_pressed(KeyCode::BracketRight) {
        c.strength = (c.strength + 0.05).min(MAX_FORCE);
    }
    if keys.just_pressed(KeyCode::BracketLeft) {
        c.strength = (c.strength - 0.05).max(0.0);
    }
    if keys.just_pressed(KeyCode::KeyP) {
        c.swap_pedals = !c.swap_pedals;
    }

    let held = |options: &[KeyCode]| keys.any_pressed(options.iter().copied());
    let left = held(&[KeyCode::KeyA, KeyCode::ArrowLeft]);
    let right = held(&[KeyCode::KeyD, KeyCode::ArrowRight]);
    let has_wheel = c.wheel.device.is_some();

    if left || right || !has_wheel {
        // Ease keyboard steering in, and let go faster than it builds.
        let target = f32::from(right) - f32::from(left);
        let rate = if target == 0.0 { 9.0 } else { 5.0 };
        let step = rate * time.delta_secs();
        c.drive.steer += (target - c.drive.steer).clamp(-step, step);
    } else {
        c.drive.steer = (c.wheel.steering_deg / FULL_STEER_DEG).clamp(-1.0, 1.0);
    }

    // Pedals rest at +1 and read -1 when pressed. Ignore the first few percent.
    let pedal = |axis: usize| {
        let v = c.wheel.axes.get(axis).map_or(0.0, |v| (1.0 - v) / 2.0);
        ((v - 0.04) / 0.9).clamp(0.0, 1.0)
    };
    let (gas, brake) = if c.swap_pedals { (BRAKE, THROTTLE) } else { (THROTTLE, BRAKE) };
    let key = |options: &[KeyCode]| f32::from(held(options));
    c.drive.throttle = pedal(gas).max(key(&[KeyCode::KeyW, KeyCode::ArrowUp]));
    c.drive.brake = pedal(brake).max(key(&[KeyCode::KeyS, KeyCode::ArrowDown]));
    c.drive.boost = held(&[KeyCode::Space]) || c.wheel.buttons.contains(&RIGHT_PADDLE);
    c.drive.lob =
        held(&[KeyCode::ShiftLeft, KeyCode::ShiftRight]) || c.wheel.buttons.contains(&LEFT_PADDLE);
}

pub fn feedback(game: Res<Game>, c: Res<Controls>) {
    let Some(link) = &c.link else { return };
    let w = &game.world;
    let driving = !game.paused && !game.away && !game.bot && w.phase != Phase::Done && w.crashed <= 0.0;
    let effect = if driving {
        // Heavier with speed, then lighter as the front tires run out of grip.
        let weight = 0.15 + 0.85 * (w.car.speed / 60.0).min(1.0);
        let lightness = 1.0 - 0.35 * w.car.grip_used.powi(4);
        Effect::Drive {
            stiffness: weight * lightness,
            vibration: 0.05 * (w.car.speed / 70.0).min(1.0) + game.scraping * 0.8,
        }
    } else if !game.paused && w.crashed > 0.0 {
        // Lets the crash jolt play out with no steering pull.
        Effect::Drive { stiffness: 0.0, vibration: 0.0 }
    } else {
        Effect::Off
    };
    link.send(Command {
        effect,
        strength: c.strength,
        invert: true,
        kick_id: game.kick_id,
        kick: game.kick,
    });
}
