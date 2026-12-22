//! Keyboard and wheel input, and what the wheel feels like in return.

use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use std::f32::consts::PI;

use sim::{Help, Input, Phase, wrap};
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
    /// How far the key for the gas has got, 0..1.
    key_gas: f32,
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
            key_gas: 0.0,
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
    // A key is all or nothing, but a foot takes a moment, and the tires need it.
    let rate = if gas_key > 0.0 { 4.0 } else { 7.0 };
    let step = rate * time.delta_secs();
    c.key_gas += (gas_key - c.key_gas).clamp(-step, step);
    c.raw.throttle = pedal(gas).max(c.pad.triggers[1]).max(c.key_gas);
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
    // A steering wheel points the front wheels directly. Thumbs and keys get as much as the
    // tires can use.
    let at_wheel = has_wheel && !left && !right && c.pad_steers.is_none();
    c.raw.raw_steering = at_wheel && settings.handling != Help::Relaxed;
    c.raw.help = settings.handling;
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
fn hum(car: &sim::Car, road: sim::Road, scraping: f32) -> [f32; 2] {
    let moving = (car.speed.abs() / 25.0).min(1.0);
    let slide = car.wheelspin * (0.3 + 0.7 * moving);
    // Front tires on their way to what they can hold. It starts well before that.
    let scrub = ((car.grip_used - 0.6) / 0.4).clamp(0.0, 1.0).powi(2) * moving;
    let rough = if car.on_rough(road) { moving } else { 0.0 };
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
    mut felt: Local<Felt>,
) {
    let changing = punch.vibration.is_some_and(|v| v != settings.vibration) || game.hands_off && punch.left > 0.0;
    let punched = punch.step(&game.world.car, settings.vibration, time.delta_secs());
    let Some(link) = &c.link else { return };
    link.send(Command {
        // Nobody is holding the wheel while a gamepad steers.
        effect: if c.pad_steers.is_some() { Effect::Off } else { felt.smooth(effect(&game, &c.raw, settings.wheel_range), time.delta_secs()) },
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
            let [low, high] = if drives { hum(&w.car, w.road, game.scraping) } else { [0.0; 2] };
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

/// How hard the front tires pull at the wheel. The limits are in the `wheel` crate, and
/// this can only ever choose something below them.
const ALIGN: f32 = 1.5;
/// Degrees from the middle to which the wheel crate pulls at most.
const FURTHEST: f32 = 90.0;

/// Up to this angle, in radians, it pulls to the middle and not to where the car goes. A
/// wheel that answers to every little sway of the car swings by itself at speed.
const STRAIGHT: f32 = 0.09;

/// What the wheel does at the moment, so that nothing about it ever jumps.
#[derive(Default)]
pub struct Felt {
    stiffness: f32,
    center: f32,
}

impl Felt {
    /// Follows within a few hundredths of a second. Letting go is not delayed.
    fn smooth(&mut self, effect: Effect, dt: f32) -> Effect {
        let Effect::Drive { stiffness, vibration, center } = effect else {
            *self = Self::default();
            return effect;
        };
        let share = 1.0 - (-dt / 0.025).exp();
        self.center += (center - self.center) * share;
        self.stiffness += (stiffness - self.stiffness) * share;
        Effect::Drive { stiffness: self.stiffness, vibration, center: self.center }
    }
}

/// Where the front tires would turn the wheel, in degrees, and how hard they pull it there
/// for every degree, as `Effect::Drive` has it.
///
/// Tires roll where they are going, so that is where the wheel wants to be. In a corner it
/// pulls back to the middle, and in a slide into the countersteer. They pull harder the more
/// they are bent and the more weight is on them, up to shortly before they let go: then it
/// goes light, which is how one feels it coming.
fn aligning(car: &sim::Car, input: &Input, weather: sim::Weather, range: f32) -> (f32, f32) {
    let at = |angle: f32| car.steer_to(angle, input, weather) * range;
    let goes = car.natural();
    let (rests, now) = (at(goes.signum() * (goes.abs() - STRAIGHT).max(0.0)), at(car.steered));
    let off = (rests - now).abs();
    // Close to the middle the two cancel out, and it is as stiff as it gets.
    let stiffness = if off < 3.0 { 1.0 } else { (70.0 * ALIGN * car.align.abs() / off).min(1.0) };
    // The wheel crate pulls no further round than this. Hands that are past it already, on
    // the way to where the tires want them, are left alone instead of being pulled back.
    let past = if rests.abs() > FURTHEST { ((FURTHEST - now * rests.signum()) / 20.0).clamp(0.0, 1.0) } else { 1.0 };
    (rests.clamp(-FURTHEST, FURTHEST), stiffness * past)
}

fn effect(game: &Game, input: &Input, range: f32) -> Effect {
    let w = &game.world;
    // A menu, a pause, the bot or another window in front always means no force.
    if game.paused || game.hands_off || game.bot || w.phase == Phase::Done || w.foot.is_some() {
        Effect::Off
    } else if w.crashed > 0.0 {
        // Lets the crash jolt play out with no steering pull.
        Effect::Drive { stiffness: 0.0, vibration: 0.0, center: 0.0 }
    } else {
        // Next to nothing at parking speed.
        let weight = 0.15 + 0.85 * (w.car.speed.abs() / 45.0).min(1.0);
        let (rests, stiffness) = aligning(&w.car, input, w.weather, range);
        Effect::Drive {
            stiffness: weight * stiffness,
            // Flat tires and bent steering tug at it as well. This only moves where it wants
            // to be: how hard it may pull is up to the limiter, as always.
            center: (rests + w.car.damage.tug(w.harm) * TUG).clamp(-FURTHEST, FURTHEST),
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
        assert_eq!(hum(&car, sim::Road::LongDrive, 0.0), [0.0; 2], "an easy drive is quiet");
        car.damage.set(sim::Part::RearLeft, 80);
        let flat = hum(&car, sim::Road::LongDrive, 0.0);
        assert!(flat[0] > 0.05 && flat[0] < 0.2 && flat[0] > flat[1], "a flat tire is felt, a little");
        car.damage = default();
        car.wheelspin = 0.4;
        let small = hum(&car, sim::Road::LongDrive, 0.0);
        car.wheelspin = 1.0;
        let big = hum(&car, sim::Road::LongDrive, 0.0);
        assert!(small[1] > 0.1 && big[1] > small[1] && big[1] > big[0]);
        car.wheelspin = 0.0;
        car.x = 11.9;
        assert!(hum(&car, sim::Road::LongDrive, 0.0)[0] > 0.3, "the shoulder is rough");
        car.speed = 0.0;
        assert_eq!(hum(&car, sim::Road::LongDrive, 0.0), [0.0; 2], "but not when parked on it");
        car.launch = 1.0;
        assert!(hum(&car, sim::Road::LongDrive, 0.0)[0] > 0.3);
    }

    #[test]
    fn force_is_only_on_while_a_person_drives() {
        let game = |change: fn(&mut Game)| {
            let mut g = Game::new(default(), default(), false);
            g.hands_off = false;
            g.world.phase = Phase::Playing;
            change(&mut g);
            effect(&g, &Input { raw_steering: true, ..Input::default() }, 180.0)
        };
        assert!(matches!(game(|_| ()), Effect::Drive { .. }));
        // Nor may what a broken car does to the wheel.
        let flat = |g: &mut Game| {
            g.world.car.speed = 40.0;
            g.world.car.damage.set(sim::Part::FrontLeft, 80);
        };
        assert!(matches!(game(flat), Effect::Drive { center, .. } if center != 0.0));
        for off in [
            game(|g| g.hands_off = true),
            game(|g| g.paused = true),
            game(|g| g.bot = true),
            game(|g| g.world.phase = Phase::Done),
            game(|g| g.world.foot = Some(sim::Walker::at(0.0, 0.0, 0.0))),
            // A crash must not let any through either.
            game(|g| (g.world.crashed, g.hands_off) = (0.5, true)),
            game(|g| (g.world.crashed, g.paused) = (0.5, true)),
            game(|g| (g.world.car.damage, g.paused) = (crate::wear::parse("front-left=80"), true)),
        ] {
            assert_eq!(off, Effect::Off);
        }
    }

    /// Turns the wheel for a tenth of a second at speed, and lets go. It has to come to rest, and not swing up.
    #[test]
    fn a_wheel_let_go_of_calms_down() {
        const RANGE: f32 = 180.0;
        for (speed, from) in [(45.0, 40.0), (67.0, 40.0), (85.0, 20.0)] {
            let mut g = Game::new(default(), default(), false);
            g.world = sim::World::with_mode(1, 100_000.0, sim::Mode::Race);
            (g.hands_off, g.world.phase) = (false, Phase::Playing);
            (g.world.car.s, g.world.car.speed, g.world.car.gear) = (700.0, speed, 5);
            let (mut felt, mut limiter) = (Felt::default(), wheel::limiter::Limiter::default());
            // Degrees and degrees a second, of a wheel like a G29.
            let (mut angle, mut rate, mut widest) = (from, 0.0_f32, 0.0_f32);
            for frame in 0..360 {
                g.world.car.x = 0.0;
                if frame < 6 {
                    (angle, rate) = (from, 0.0);
                }
                let input = Input { raw_steering: true, steer: (angle / RANGE).clamp(-1.0, 1.0), throttle: 0.4, ..default() };
                for _ in 0..4 {
                    g.world.step(input, &mut Vec::new());
                }
                let Effect::Drive { stiffness, center, .. } = felt.smooth(effect(&g, &input, RANGE), 1.0 / 60.0) else { panic!() };
                for _ in 0..8 {
                    let dt = 1.0 / 480.0;
                    // As the wheel crate has it.
                    let pull = ((center - angle) / 70.0 * stiffness).clamp(-1.0, 1.0) - (rate / 900.0).clamp(-0.5, 0.5);
                    let force = limiter.step(Some(pull.clamp(-1.0, 1.0) * wheel::limiter::MAX_FORCE), rate, dt);
                    let rubs = 0.12 * (rate / 5.0).clamp(-1.0, 1.0);
                    rate += ((force * 2.1 - rubs) / 0.035).to_degrees() * dt;
                    angle += rate * dt;
                }
                if frame > 240 {
                    widest = widest.max(angle.abs());
                }
            }
            assert!(widest < from * 0.5 && g.world.car.drift.abs() < 0.1, "at {speed} m/s it still swings {widest} degrees");
        }
    }
}
