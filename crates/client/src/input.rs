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
const CLUTCH: usize = 3;
const CROSS: usize = 0;
const SQUARE: usize = 1;
const CIRCLE: usize = 2;
const RIGHT_TRIGGER: usize = 6;
const LEFT_TRIGGER: usize = 7;

#[derive(Resource)]
pub struct Controls {
    /// What the car gets. Neutral while a menu is up.
    pub drive: Input,
    /// What the player is doing, for the live display in the settings.
    pub raw: Input,
    pub wheel: Telemetry,
    /// How far round the steering wheel in the car is, in radians.
    pub turned: f32,
    /// The cross button on the wheel went down.
    pub cross: bool,
    /// Wheel buttons held in the last frame.
    before: Vec<usize>,
    /// Missing when taking pictures, so a second copy never grabs the wheel.
    link: Option<Wheel>,
}

impl Controls {
    pub fn new(use_wheel: bool) -> Self {
        Self {
            drive: Input::default(),
            raw: Input::default(),
            wheel: Telemetry::default(),
            turned: 0.0,
            cross: false,
            before: Vec::new(),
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
        c.before = std::mem::take(&mut c.wheel.buttons);
        c.wheel = link.telemetry();
    }
    let button = |b: usize| c.wheel.buttons.contains(&b);
    let pressed = |b: usize| button(b) && !c.before.contains(&b);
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
        if keys.just_pressed(KeyCode::KeyC) || pressed(CIRCLE) {
            settings.view = settings.view.step(1);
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
    // The paddles change gear with a manual gearbox, and the buttons behind them
    // always boost and lob.
    let manual = settings.manual;
    c.raw.boost = held(&[KeyCode::ShiftLeft, KeyCode::ShiftRight])
        || button(RIGHT_TRIGGER)
        || (!manual && button(RIGHT_PADDLE));
    c.raw.lob = held(&[KeyCode::ControlLeft, KeyCode::ControlRight])
        || button(LEFT_TRIGGER)
        || (!manual && button(LEFT_PADDLE));
    c.raw.handbrake = held(&[KeyCode::Space]) || button(SQUARE) || pedal(CLUTCH) > 0.5;
    c.cross = pressed(CROSS);
    c.raw.manual = manual;
    c.raw.raw_steering = !settings.steering_help;
    c.raw.shift_up = keys.just_pressed(KeyCode::KeyE) || (manual && pressed(RIGHT_PADDLE));
    c.raw.shift_down = keys.just_pressed(KeyCode::KeyQ) || (manual && pressed(LEFT_PADDLE));
    // One press is one gear: it waits here until the rules have taken a step.
    let waiting = (c.drive.shift_up, c.drive.shift_down);
    c.drive = if game.hands_off { Input::default() } else { c.raw };
    if !game.hands_off {
        c.drive.shift_up |= waiting.0;
        c.drive.shift_down |= waiting.1;
    }
    let turned = if game.bot {
        game.world.car.steered * 3.0
    } else if has_wheel && !left && !right {
        c.wheel.steering_deg.to_radians()
    } else {
        c.drive.steer * 1.9
    };
    c.turned += (turned - c.turned) * (time.delta_secs() * 25.0).min(1.0);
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
        Effect::Drive { stiffness: 0.0, vibration: 0.0, center: 0.0 }
    } else {
        // Heavier with speed, then lighter as the front tires run out of grip.
        let weight = 0.15 + 0.85 * (w.car.speed.abs() / 60.0).min(1.0);
        let lightness = 1.0 - 0.35 * w.car.grip_used.powi(4);
        Effect::Drive {
            stiffness: weight * lightness,
            // In a slide the wheel turns itself towards the way the car is going.
            center: (-w.car.drift * 75.0).clamp(-60.0, 60.0),
            vibration: 0.05 * (w.car.speed.abs() / 70.0).min(1.0) + game.scraping * 0.8,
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
