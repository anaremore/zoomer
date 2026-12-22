//! Keyboard and wheel input, and what the wheel feels like in return.

use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use std::f32::consts::PI;

use sim::{Input, Phase, wrap};
use wheel::{Command, Effect, Pad, Telemetry, Wheel, limiter::MAX_FORCE};

use crate::{Game, chat::Chat, settings::Settings};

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
const PAD_UP: usize = wheel::D_PAD;
const PAD_RIGHT: usize = wheel::D_PAD + 1;
const PAD_DOWN: usize = wheel::D_PAD + 2;
const PAD_LEFT: usize = wheel::D_PAD + 3;

/// Gamepad buttons, in the same list as the wheel's. Named after an Xbox controller.
pub mod pad {
    /// SDL's own numbers start here.
    pub const FIRST: usize = 200;
    pub const A: usize = 200;
    pub const B: usize = 201;
    pub const X: usize = 202;
    pub const Y: usize = 203;
    pub const MENU: usize = 206;
    pub const LEFT_STICK: usize = 207;
    pub const RIGHT_STICK: usize = 208;
    pub const LB: usize = 209;
    pub const RB: usize = 210;
    pub const UP: usize = 211;
    pub const DOWN: usize = 212;
    pub const LEFT: usize = 213;
    pub const RIGHT: usize = 214;
    // The left stick pushed most of the way, for the menus.
    pub const STICK_UP: usize = 230;
    pub const STICK_DOWN: usize = 231;
    pub const STICK_LEFT: usize = 232;
    pub const STICK_RIGHT: usize = 233;
}

/// Takes the slack out of a stick, and makes small corrections easier.
fn stick(v: f32) -> f32 {
    let far = ((v.abs() - 0.12) / 0.85).clamp(0.0, 1.0);
    far.powf(1.5) * v.signum()
}

/// Everything held on a gamepad, as numbers from `pad`.
fn held_on(p: &Pad) -> impl Iterator<Item = usize> {
    let [x, y] = p.left;
    let ways = [
        (y < -0.6, pad::STICK_UP),
        (y > 0.6, pad::STICK_DOWN),
        (x < -0.6, pad::STICK_LEFT),
        (x > 0.6, pad::STICK_RIGHT),
    ];
    let ways = ways.into_iter().filter_map(|(on, b)| on.then_some(b));
    p.buttons.clone().into_iter().map(|b| pad::FIRST + b).chain(ways)
}

/// What the player last used, so that hints name the right buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Device {
    #[default]
    Keyboard,
    Gamepad,
    Wheel,
}

#[derive(Resource)]
pub struct Controls {
    /// What the car gets. Neutral while a menu is up.
    pub drive: Input,
    /// What the player is doing, for the live display in the settings.
    pub raw: Input,
    /// The wheel. Its buttons include those of the gamepad, see `pad`.
    pub wheel: Telemetry,
    pub pad: Pad,
    /// The gamepad steers, and has since the wheel was at this many degrees.
    pad_steers: Option<f32>,
    /// How far round the steering wheel in the car is, in radians.
    pub turned: f32,
    /// Looking around: how far to the right and up, in radians.
    pub glance: Vec2,
    /// Seconds since the player last moved the view.
    settled: f32,
    /// Where the camera looks while on foot: to the right of the road ahead, and up.
    pub orbit: Vec2,
    was_on_foot: bool,
    /// Cross on the wheel or A on a gamepad went down.
    pub confirm: bool,
    pub device: Device,
    /// Buttons held in the last frame.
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
            pad: Pad::default(),
            pad_steers: None,
            turned: 0.0,
            glance: Vec2::ZERO,
            settled: 0.0,
            orbit: Vec2::ZERO,
            was_on_foot: false,
            confirm: false,
            device: Device::default(),
            before: Vec::new(),
            pedals: Pedals::default(),
            link: use_wheel.then(Wheel::start),
        }
    }

    /// What the buttons are called on whatever the player holds.
    pub fn names(&self) -> Names {
        match self.device {
            Device::Keyboard => Names { door: "C", fix: "E" },
            Device::Gamepad => Names { door: "D-pad down", fix: "X" },
            Device::Wheel => Names { door: "Arrow pad up", fix: "Cross" },
        }
    }
}

pub struct Names {
    pub door: &'static str,
    pub fix: &'static str,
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
    chat: Res<Chat>,
    mut settings: ResMut<Settings>,
    mut c: ResMut<Controls>,
) {
    let c = &mut *c;
    if let Some(link) = &c.link {
        c.wheel = link.telemetry();
        c.pad = link.pad();
        c.wheel.buttons.extend(held_on(&c.pad));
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
        // Alt+Tab leaves the game, it does not change the view.
        let tab = keys.just_pressed(KeyCode::Tab)
            && !keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
        if tab || pressed(CIRCLE) || pressed(pad::Y) {
            settings.view = settings.view.step(1);
        }
    }

    let held = |options: &[KeyCode]| keys.any_pressed(options.iter().copied());
    let left = held(&[KeyCode::KeyA, KeyCode::ArrowLeft]);
    let right = held(&[KeyCode::KeyD, KeyCode::ArrowRight]);
    let has_wheel = c.wheel.device.is_some();

    // Whatever was used last steers.
    let tilt = stick(c.pad.left[0]);
    if left || right || c.pad.name.is_none() {
        c.pad_steers = None;
    } else if tilt != 0.0 && c.pad_steers.is_none() {
        c.pad_steers = Some(c.wheel.steering_deg);
    } else if c.pad_steers.is_some_and(|from| (from - c.wheel.steering_deg).abs() > 15.0) {
        c.pad_steers = None;
    }
    if c.pad_steers.is_some() {
        // A thumb is quicker than any steering wheel, so ease that in a little.
        let step = 9.0 * time.delta_secs();
        c.raw.steer += (tilt - c.raw.steer).clamp(-step, step);
    } else if left || right || !has_wheel {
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
    let gas_key = key(&[KeyCode::KeyW, KeyCode::ArrowUp]).max(f32::from(chat.gas));
    c.raw.throttle = pedal(gas).max(c.pad.triggers[1]).max(gas_key);
    c.raw.brake = pedal(brake).max(c.pad.triggers[0]).max(key(&[KeyCode::KeyS, KeyCode::ArrowDown]));
    // The paddles change gear with a manual gearbox, and the buttons behind them
    // always boost and lob.
    let manual = settings.manual;
    c.raw.boost = held(&[KeyCode::ShiftLeft, KeyCode::ShiftRight])
        || button(RIGHT_TRIGGER)
        || button(pad::B)
        || (!manual && button(RIGHT_PADDLE));
    c.raw.lob = held(&[KeyCode::ControlLeft, KeyCode::ControlRight])
        || button(LEFT_TRIGGER)
        || button(pad::X)
        || (!manual && button(LEFT_PADDLE));
    c.raw.handbrake = held(&[KeyCode::Space]) || button(SQUARE) || button(pad::A) || pedal(CLUTCH) > 0.5;
    c.confirm = pressed(CROSS) || pressed(pad::A);
    let new = |b: &&usize| !c.before.contains(b);
    if keys.get_just_pressed().next().is_some() {
        c.device = Device::Keyboard;
    } else if let Some(&b) = c.wheel.buttons.iter().find(new) {
        c.device = if b >= pad::FIRST { Device::Gamepad } else { Device::Wheel };
    } else if tilt != 0.0 || c.pad.triggers.iter().chain(&c.pad.left).chain(&c.pad.right).any(|v| v.abs() > 0.3) {
        c.device = Device::Gamepad;
    } else if pedals[THROTTLE..].iter().any(|p| *p > 0.3) {
        c.device = Device::Wheel;
    }
    c.raw.manual = manual;
    c.raw.raw_steering = !settings.steering_help;
    c.raw.shift_up = keys.just_pressed(KeyCode::KeyE) || pressed(pad::RB) || (manual && pressed(RIGHT_PADDLE));
    c.raw.shift_down = keys.just_pressed(KeyCode::KeyQ) || pressed(pad::LB) || (manual && pressed(LEFT_PADDLE));
    c.raw.door = keys.just_pressed(KeyCode::KeyC) || pressed(PAD_UP) || pressed(pad::DOWN);
    // One press is one gear, or one way through a door: it waits here until the rules
    // have taken a step.
    let waiting = (c.drive.shift_up, c.drive.shift_down);
    let pressed_before = (c.drive.door, c.drive.jump);
    c.drive = if game.hands_off {
        Input::default()
    } else if game.world.foot.is_some() {
        // Forward is where the camera looks. Whoever sits at a wheel walks with the pedals.
        let ahead = (c.raw.throttle.max(0.0) - c.raw.brake - c.pad.left[1] * (1.0 - c.pad.triggers[1])).clamp(-1.0, 1.0);
        let aside = (f32::from(right) - f32::from(left) + c.pad.left[0]).clamp(-1.0, 1.0);
        let push = ahead.hypot(aside);
        let share = if push < 0.15 { 0.0 } else { 1.0 / push.max(1.0) };
        let (sin, cos) = c.orbit.x.sin_cos();
        Input {
            door: c.raw.door,
            walk: ((ahead * sin + aside * cos) * share, (ahead * cos - aside * sin) * share),
            run: c.raw.boost,
            jump: keys.just_pressed(KeyCode::Space) || pressed(SQUARE) || pressed(pad::A),
            fix: held(&[KeyCode::KeyE]) || button(CROSS) || button(pad::X),
            ..Input::default()
        }
    } else {
        c.raw
    };
    if !game.hands_off {
        c.drive.shift_up |= waiting.0;
        c.drive.shift_down |= waiting.1;
        c.drive.door |= pressed_before.0;
        c.drive.jump |= pressed_before.1;
    }
    let turned = if game.bot {
        game.world.car.steered * 3.0
    } else if has_wheel && !left && !right && c.pad_steers.is_none() {
        c.wheel.steering_deg.to_radians()
    } else {
        c.drive.steer * 1.9
    };
    c.turned += (turned - c.turned) * (time.delta_secs() * 25.0).min(1.0);
    c.before.clone_from(&c.wheel.buttons);
}

/// Drag with the right mouse button to look around the car, tilt the right stick, or hold
/// a direction on the wheel's pad to look left, right or back. The view returns by itself while driving.
pub fn look_around(
    mouse: Res<ButtonInput<MouseButton>>,
    moved: Res<AccumulatedMouseMotion>,
    time: Res<Time<Real>>,
    game: Res<Game>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut c: ResMut<Controls>,
) {
    let dt = time.delta_secs().min(0.05);
    let on_foot = game.world.foot.as_ref();
    if let Some(walker) = on_foot.filter(|_| !c.was_on_foot) {
        c.orbit = Vec2::new(walker.yaw, -0.15);
    }
    c.was_on_foot = on_foot.is_some();
    // On foot the mouse always moves the view. Runs without anybody leave it alone.
    let walks = on_foot.is_some() && !game.hands_off && !game.bot && c.link.is_some();
    let drag = (mouse.pressed(MouseButton::Right) || walks) && !game.hands_off;
    // Held in place, so a long drag never runs into the edge of the screen.
    let grab = if drag { CursorGrabMode::Locked } else { CursorGrabMode::None };
    if cursor.grab_mode != grab {
        cursor.grab_mode = grab;
        cursor.visible = !drag;
    }
    let pad = |b: usize| !game.hands_off && c.wheel.buttons.contains(&b);
    let side = f32::from(pad(PAD_RIGHT)) - f32::from(pad(PAD_LEFT));
    let way = if pad(PAD_DOWN) { Some(PI - side * 0.8) } else { (side != 0.0).then_some(side * 1.4) };
    let tilt = if game.hands_off { Vec2::ZERO } else { Vec2::from(c.pad.right.map(stick)) };
    c.settled += dt;
    if on_foot.is_some() {
        c.glance = Vec2::ZERO;
        let mut by = tilt * Vec2::new(2.9, -1.9) * dt + Vec2::new(side * 2.4 * dt, 0.0);
        if drag {
            by += moved.delta * Vec2::new(0.0028, -0.0022);
        }
        c.orbit = Vec2::new(wrap(c.orbit.x + by.x), (c.orbit.y + by.y).clamp(-1.1, 0.5));
    } else if drag {
        let turned = c.glance + moved.delta * Vec2::new(0.005, 0.004);
        c.glance = Vec2::new(wrap(turned.x), turned.y.clamp(-0.5, 1.1));
        c.settled = 0.0;
    } else if tilt != Vec2::ZERO {
        // The view goes where the stick points: all the way over looks straight back.
        let to = Vec2::new(tilt.x * PI * 0.98, -tilt.y * 0.7);
        let glance = c.glance;
        c.glance += (to - glance) * (dt * 9.0).min(1.0);
        c.settled = f32::MAX;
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

/// What the gamepad has yet to say about things that only happen once.
#[derive(Default)]
pub struct Punch {
    left: f32,
    boosting: bool,
    launch: f32,
    vibration: Option<f32>,
}

/// Seconds that a punch takes.
const PUNCH: f32 = 0.22;

impl Punch {
    /// 0..1: the boost coming in, a launch let go, or a taste of the new setting.
    fn step(&mut self, car: &sim::Car, vibration: f32, dt: f32) -> f32 {
        let boost = car.boosting && !self.boosting;
        let launched = car.launch > 0.3 && car.launch < self.launch;
        let changed = self.vibration.is_some_and(|v| v != vibration);
        // It counts down for a while after a launch, which is still the same one.
        if boost || launched || changed {
            self.left = PUNCH;
        }
        self.boosting = car.boosting;
        self.launch = if launched { 0.0 } else if car.launch < 0.3 || self.launch > 0.0 { car.launch } else { 0.0 };
        self.vibration = Some(vibration);
        self.left = (self.left - dt).max(0.0);
        self.left / PUNCH
    }
}

/// What the heavy and the light motor of a gamepad do while driving, 0..1.
fn hum(car: &sim::Car, scraping: f32) -> [f32; 2] {
    let moving = (car.speed.abs() / 25.0).min(1.0);
    let slide = car.wheelspin * (0.3 + 0.7 * moving);
    // Front tires past what they can hold.
    let scrub = ((car.grip_used - 0.85) / 0.15).clamp(0.0, 1.0) * moving;
    let rough = if car.on_rough() { moving } else { 0.0 };
    // Held back at the line, not the moment of grip after it.
    let launch = if moving < 0.1 { car.launch } else { 0.0 };
    let boost = if car.boosting { 1.0 } else { 0.0 };
    // A flat tire flaps, and wheels that point the wrong way scrub.
    let broken = |p: &sim::Part| car.damage.step(*p) == 2;
    let flat = sim::Part::TIRES.iter().filter(|p| broken(p)).count().min(2) as f32 * moving;
    let bent = if broken(&sim::Part::Steering) { moving } else { 0.0 };
    let low = 0.12 * flat + 0.18 * slide + 0.40 * rough + 0.50 * scraping + 0.12 * boost + 0.35 * launch;
    let high = 0.06 * flat + 0.08 * bent + 0.45 * slide + 0.15 * scrub + 0.25 * rough + 0.35 * scraping + 0.20 * launch;
    [low.min(1.0), high.min(1.0)]
}

pub fn feedback(
    game: Res<Game>,
    settings: Res<Settings>,
    c: Res<Controls>,
    time: Res<Time<Real>>,
    mut punch: Local<Punch>,
) {
    let changing = punch.vibration.is_some_and(|v| v != settings.vibration) || game.hands_off && punch.left > 0.0;
    let punched = punch.step(&game.world.car, settings.vibration, time.delta_secs());
    let Some(link) = &c.link else { return };
    link.send(Command {
        // Nobody is holding the wheel while a gamepad steers.
        effect: if c.pad_steers.is_some() { Effect::Off } else { effect(&game) },
        // Only in the hands of whoever plays with it, and never behind a menu, except to
        // try the setting.
        rumble: if c.device == Device::Gamepad && (changing || !(game.paused || game.hands_off || game.bot)) {
            settings.vibration
        } else {
            0.0
        },
        hum: {
            let w = &game.world;
            let drives = !game.hands_off && w.phase != Phase::Done && w.foot.is_none() && w.crashed <= 0.0;
            let [low, high] = if drives { hum(&w.car, game.scraping) } else { [0.0; 2] };
            [low.max(0.6 * punched), high.max(0.3 * punched)]
        },
        strength: settings.wheel_strength,
        invert: true,
        kick_id: game.kick_id,
        kick: game.kick,
    });
}

/// Degrees the wheel turns by itself for every m/s^2 that a broken car pulls sideways.
const TUG: f32 = 5.0;

/// How much a flat front tire shakes the wheel.
fn flapping(w: &sim::World) -> f32 {
    let flats = sim::Part::TIRES[..2].iter().filter(|p| w.car.damage.step(**p) == 2).count();
    flats as f32 * 0.12 * (w.car.speed.abs() / 25.0).min(1.0)
}

fn effect(game: &Game) -> Effect {
    let w = &game.world;
    // A menu, a pause, the bot or another window in front always means no force.
    if game.paused || game.hands_off || game.bot || w.phase == Phase::Done || w.foot.is_some() {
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
            // Flat tires and bent steering tug at it as well. This only moves where it wants
            // to be: how hard it may pull is up to the limiter, as always.
            center: (-w.car.drift * 75.0 + w.car.damage.tug(w.harm) * TUG).clamp(-60.0, 60.0),
            vibration: 0.05 * (w.car.speed.abs() / 70.0).min(1.0) + game.scraping * 0.8 + flapping(w),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gamepad_hums_with_the_drive() {
        let mut car = sim::Car::new(sim::CarKind::Coupe);
        car.x = 0.0;
        car.speed = 40.0;
        assert_eq!(hum(&car, 0.0), [0.0; 2], "an easy drive is quiet");
        car.damage.set(sim::Part::RearLeft, 80);
        let flat = hum(&car, 0.0);
        assert!(flat[0] > 0.05 && flat[0] < 0.2 && flat[0] > flat[1], "a flat tire is felt, a little");
        car.damage = default();
        car.wheelspin = 0.4;
        let small = hum(&car, 0.0);
        car.wheelspin = 1.0;
        let big = hum(&car, 0.0);
        assert!(small[1] > 0.1 && big[1] > small[1] && big[1] > big[0]);
        car.wheelspin = 0.0;
        car.x = 11.9;
        assert!(hum(&car, 0.0)[0] > 0.3, "the shoulder is rough");
        car.speed = 0.0;
        assert_eq!(hum(&car, 0.0), [0.0; 2], "but not when parked on it");
        car.launch = 1.0;
        assert!(hum(&car, 0.0)[0] > 0.3);
    }

    #[test]
    fn a_launch_and_a_boost_punch_once() {
        let mut car = sim::Car::new(sim::CarKind::Coupe);
        let mut p = Punch::default();
        let mut punches = 0;
        let mut before = 0.0;
        let mut step = |car: &sim::Car, vibration: f32| {
            let now = p.step(car, vibration, 1.0 / 60.0);
            punches += i32::from(now > before);
            before = now;
            punches
        };
        for i in 0..=60 {
            car.launch = i as f32 / 60.0;
            assert_eq!(step(&car, 0.8), 0);
        }
        for i in 0..100 {
            car.launch = 1.0 - i as f32 / 100.0;
            step(&car, 0.8);
        }
        assert_eq!(step(&car, 0.8), 1);
        car.boosting = true;
        for _ in 0..60 {
            step(&car, 0.8);
        }
        assert_eq!(step(&car, 0.8), 2);
        assert_eq!(step(&car, 0.5), 3);
    }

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
    fn a_flat_tire_tugs_at_the_wheel_and_only_while_somebody_drives() {
        let game = |part: sim::Part, change: fn(&mut Game)| {
            let mut g = Game::new(default(), default(), false);
            (g.hands_off, g.world.phase, g.world.car.speed) = (false, Phase::Playing, 40.0);
            g.world.car.damage.set(part, 80);
            change(&mut g);
            effect(&g)
        };
        let center = |e: Effect| if let Effect::Drive { center, vibration, stiffness } = e {
            assert!((0.0..=1.0).contains(&stiffness) && (0.0..=1.0).contains(&vibration));
            center
        } else {
            panic!("{e:?}")
        };
        assert!(center(game(sim::Part::FrontLeft, |_| ())) < -5.0);
        assert!(center(game(sim::Part::FrontRight, |_| ())) > 5.0);
        assert!(center(game(sim::Part::Steering, |_| ())) > 5.0);
        assert_eq!(center(game(sim::Part::Engine, |_| ())), 0.0);
        // Everything at once still asks for no more than a slide does.
        let all = |g: &mut Game| sim::Part::ALL.into_iter().step_by(2).for_each(|p| g.world.car.damage.set(p, 100));
        assert!(center(game(sim::Part::FrontRight, all)).abs() <= 60.0);
        assert_eq!(game(sim::Part::FrontLeft, |g| g.hands_off = true), Effect::Off);
        assert_eq!(game(sim::Part::FrontLeft, |g| g.bot = true), Effect::Off);
        assert_eq!(
            game(sim::Part::FrontLeft, |g| g.world.crashed = 0.5),
            Effect::Drive { stiffness: 0.0, vibration: 0.0, center: 0.0 }
        );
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
            game(|g| g.world.foot = Some(sim::Walker::at(0.0, 0.0, 0.0))),
            // A crash must not let any through either.
            game(|g| (g.world.crashed, g.hands_off) = (0.5, true)),
            game(|g| (g.world.crashed, g.paused) = (0.5, true)),
        ] {
            assert_eq!(off, Effect::Off);
        }
    }
}
