//! Keyboard and wheel input, and what the wheel feels like in return.

use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use std::f32::consts::PI;

use sim::{Input, Phase, wrap};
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
const PAD_RIGHT: usize = wheel::D_PAD + 1;
const PAD_DOWN: usize = wheel::D_PAD + 2;
const PAD_LEFT: usize = wheel::D_PAD + 3;

#[derive(Resource)]
pub struct Controls {
    /// What the car gets. Neutral while a menu is up.
    pub drive: Input,
    /// What the player is doing, for the live display in the settings.
    pub raw: Input,
    pub wheel: Telemetry,
    /// How far round the steering wheel in the car is, in radians.
    pub turned: f32,
    /// Looking around: how far to the right and up, in radians.
    pub glance: Vec2,
    /// Seconds since the player last moved the view.
    settled: f32,
    /// The cross button on the wheel went down.
    pub cross: bool,
    /// Wheel buttons held in the last frame.
    before: Vec<usize>,
    pedals: Pedals,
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
            glance: Vec2::ZERO,
            settled: 0.0,
            cross: false,
            before: Vec::new(),
            pedals: Pedals::default(),
            link: use_wheel.then(Wheel::start),
        }
    }
}

/// The three pedals, by axis number. One that reads as pressed when it is not would
/// hold the car on the brake, so each only counts once it has been seen released.
#[derive(Default)]
struct Pedals {
    trusted: [bool; 4],
}

impl Pedals {
    /// How far each axis is pressed, 0..1.
    fn read(&mut self, axes: &[f32]) -> [f32; 4] {
        std::array::from_fn(|i| {
            // They rest at +1 and read -1 when pressed. Ignore the first few percent.
            let Some(v) = axes.get(i) else {
                self.trusted[i] = false;
                return 0.0;
            };
            let pressed = (((1.0 - v) / 2.0 - 0.04) / 0.9).clamp(0.0, 1.0);
            self.trusted[i] |= pressed < 0.05;
            if self.trusted[i] { pressed } else { 0.0 }
        })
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

    // Whoever drives with the keyboard is not held back by a foot, or a book, resting
    // on a pedal.
    let mut pedals = c.pedals.read(&c.wheel.axes);
    if held(&[KeyCode::KeyW, KeyCode::KeyS, KeyCode::ArrowUp, KeyCode::ArrowDown]) {
        pedals = [0.0; 4];
    }
    let pedal = |axis: usize| pedals[axis];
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

/// Drag with the right mouse button to look around the car, or hold a direction on the
/// wheel's pad to look left, right or back. The view returns by itself while driving.
pub fn look_around(
    mouse: Res<ButtonInput<MouseButton>>,
    moved: Res<AccumulatedMouseMotion>,
    time: Res<Time<Real>>,
    game: Res<Game>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut c: ResMut<Controls>,
) {
    let dt = time.delta_secs().min(0.05);
    let drag = mouse.pressed(MouseButton::Right) && !game.hands_off;
    // Held in place, so a long drag never runs into the edge of the screen.
    let grab = if drag { CursorGrabMode::Locked } else { CursorGrabMode::None };
    if cursor.grab_mode != grab {
        cursor.grab_mode = grab;
        cursor.visible = !drag;
    }
    let pad = |b: usize| !game.hands_off && c.wheel.buttons.contains(&b);
    let side = f32::from(pad(PAD_RIGHT)) - f32::from(pad(PAD_LEFT));
    let way = if pad(PAD_DOWN) { Some(PI - side * 0.8) } else { (side != 0.0).then_some(side * 1.4) };
    c.settled += dt;
    if drag {
        let turned = c.glance + moved.delta * Vec2::new(0.005, 0.004);
        c.glance = Vec2::new(wrap(turned.x), turned.y.clamp(-0.5, 1.1));
        c.settled = 0.0;
    } else if let Some(way) = way {
        let step = wrap(way - c.glance.x) * (dt * 14.0).min(1.0);
        c.glance.x = wrap(c.glance.x + step);
        c.settled = f32::MAX;
    } else if game.hands_off || c.settled > 0.7 && (game.world.car.speed.abs() > 3.0 || c.settled == f32::MAX) {
        c.glance *= 1.0 - (dt * 5.0).min(1.0);
        if c.glance.length() < 0.002 {
            c.glance = Vec2::ZERO;
        }
    }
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
    fn a_pedal_counts_once_it_has_been_released() {
        let mut p = Pedals::default();
        // Connected with the brake reading half pressed and the clutch all the way.
        let stuck = [0.0, 1.0, 0.0, -1.0];
        assert_eq!(p.read(&stuck)[1..], [0.0; 3]);
        assert_eq!(p.read(&[0.0, -1.0, 0.0, -1.0])[1..], [1.0, 0.0, 0.0]);
        assert_eq!(p.read(&[0.0, 1.0, 1.0, 1.0])[1..], [0.0; 3]);
        assert_eq!(p.read(&[0.0, 1.0, -1.0, 1.0])[BRAKE], 1.0);
        // Unplugging starts over.
        p.read(&[]);
        assert_eq!(p.read(&stuck)[1..], [0.0; 3]);
    }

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
