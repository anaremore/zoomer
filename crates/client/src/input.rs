//! Keyboard and wheel input, and what the wheel feels like in return.

use bevy::prelude::*;
use sim::{Input, Phase};
use wheel::{Command, Effect, Telemetry, Wheel, limiter::MAX_FORCE};

use crate::{Game, settings::Settings};

// Axis and button numbers for a G29.
const THROTTLE: usize = 1;
const BRAKE: usize = 2;
const RIGHT_PADDLE: usize = 4;
const LEFT_PADDLE: usize = 5;

#[derive(Resource)]
pub struct Controls {
    /// What the car gets. Neutral while a menu is up.
    pub drive: Input,
    /// What the player is doing, for the live display in the settings.
    pub raw: Input,
    pub wheel: Telemetry,
    /// Missing when taking pictures, so a second copy never grabs the wheel.
    link: Option<Wheel>,
}

impl Controls {
    pub fn new(use_wheel: bool) -> Self {
        Self {
            drive: Input::default(),
            raw: Input::default(),
            wheel: Telemetry::default(),
            link: use_wheel.then(Wheel::start),
        }
    }
}

pub fn read(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    game: Res<Game>,
    mut settings: ResMut<Settings>,
    mut c: ResMut<Controls>,
) {
    let c = &mut *c;
    if let Some(link) = &c.link {
        c.wheel = link.telemetry();
    }
    if !game.hands_off {
        if keys.just_pressed(KeyCode::BracketRight) {
            settings.wheel_strength = (settings.wheel_strength + 0.05).min(MAX_FORCE);
        }
        if keys.just_pressed(KeyCode::BracketLeft) {
            settings.wheel_strength = (settings.wheel_strength - 0.05).max(0.0);
        }
        if keys.just_pressed(KeyCode::KeyP) {
            settings.swap_pedals = !settings.swap_pedals;
        }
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
        c.raw.steer += (target - c.raw.steer).clamp(-step, step);
    } else {
        c.raw.steer = (c.wheel.steering_deg / settings.wheel_range).clamp(-1.0, 1.0);
    }

    // Pedals rest at +1 and read -1 when pressed. Ignore the first few percent.
    let pedal = |axis: usize| {
        let v = c.wheel.axes.get(axis).map_or(0.0, |v| (1.0 - v) / 2.0);
        ((v - 0.04) / 0.9).clamp(0.0, 1.0)
    };
    let (gas, brake) = if settings.swap_pedals { (BRAKE, THROTTLE) } else { (THROTTLE, BRAKE) };
    let key = |options: &[KeyCode]| f32::from(held(options));
    c.raw.throttle = pedal(gas).max(key(&[KeyCode::KeyW, KeyCode::ArrowUp]));
    c.raw.brake = pedal(brake).max(key(&[KeyCode::KeyS, KeyCode::ArrowDown]));
    c.raw.boost = held(&[KeyCode::Space]) || c.wheel.buttons.contains(&RIGHT_PADDLE);
    c.raw.lob =
        held(&[KeyCode::ShiftLeft, KeyCode::ShiftRight]) || c.wheel.buttons.contains(&LEFT_PADDLE);
    c.drive = if game.hands_off { Input::default() } else { c.raw };
}

pub fn feedback(game: Res<Game>, settings: Res<Settings>, c: Res<Controls>) {
    let Some(link) = &c.link else { return };
    link.send(Command {
        effect: effect(&game),
        strength: settings.wheel_strength,
        invert: true,
        kick_id: game.kick_id,
        kick: game.kick,
    });
}

fn effect(game: &Game) -> Effect {
    let w = &game.world;
    // A menu, a pause, the bot or another window in front always means no force.
    if game.paused || game.hands_off || game.bot || w.phase == Phase::Done {
        Effect::Off
    } else if w.crashed > 0.0 {
        // Lets the crash jolt play out with no steering pull.
        Effect::Drive { stiffness: 0.0, vibration: 0.0 }
    } else {
        // Heavier with speed, then lighter as the front tires run out of grip.
        let weight = 0.15 + 0.85 * (w.car.speed / 60.0).min(1.0);
        let lightness = 1.0 - 0.35 * w.car.grip_used.powi(4);
        Effect::Drive {
            stiffness: weight * lightness,
            vibration: 0.05 * (w.car.speed / 70.0).min(1.0) + game.scraping * 0.8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn force_is_only_on_while_a_person_drives() {
        let game = |change: fn(&mut Game)| {
            let mut g = Game::new(default(), default(), false);
            g.hands_off = false;
            g.world.phase = Phase::Playing;
            change(&mut g);
            effect(&g)
        };
        assert!(matches!(game(|_| ()), Effect::Drive { .. }));
        for off in [
            game(|g| g.hands_off = true),
            game(|g| g.paused = true),
            game(|g| g.bot = true),
            game(|g| g.world.phase = Phase::Done),
            // A crash must not let any through either.
            game(|g| (g.world.crashed, g.hands_off) = (0.5, true)),
            game(|g| (g.world.crashed, g.paused) = (0.5, true)),
        ] {
            assert_eq!(off, Effect::Off);
        }
    }
}
