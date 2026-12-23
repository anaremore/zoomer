//! Keyboard and wheel input, and what the wheel feels like in return.

use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use std::f32::consts::PI;

use sim::{Help, Input, Phase, wrap};
use wheel::{Command, Effect, Pad, Telemetry, Wheel, limiter::MAX_FORCE};

use crate::{
    Game,
    binds::{AXES, Action, DEVICES, Press},
    chat::Chat,
    settings::{Settings, WHEEL_RANGE},
};

/// Goes on after a round, as it does in the menus. What the rest does is in `binds`.
const CROSS: usize = 0;

/// Gamepad buttons, in the same list as the wheel's. Named after an Xbox controller.
pub mod pad {
    /// SDL's own numbers start here.
    pub const FIRST: usize = 200;
    pub const A: usize = 200;
    pub const B: usize = 201;
    pub const X: usize = 202;
    pub const Y: usize = 203;
    pub const BACK: usize = 204;
    pub const GUIDE: usize = 205;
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

/// An axis of a gamepad in one direction, 0..1. The sticks come first, then the triggers.
pub fn pad_axis(p: &Pad, axis: u8, up: bool) -> f32 {
    let v = match axis {
        0 | 1 => p.left[usize::from(axis)],
        2 | 3 => p.right[usize::from(axis) - 2],
        4 | 5 => p.triggers[usize::from(axis) - 4],
        _ => 0.0,
    };
    if up { v.max(0.0) } else { (-v).max(0.0) }
}

/// The stick that walks, and the one that looks around, which is whichever doesn't steer.
fn sticks(p: &Pad, settings: &Settings) -> [[f32; 2]; 2] {
    let steers = settings.bound(Device::Gamepad, Action::Right);
    let right = steers.iter().flatten().any(|s| matches!(s, Press::Axis(2 | 3, _)));
    if right { [p.right, p.left] } else { [p.left, p.right] }
}

/// The one that looks around, to the right and down.
pub fn looking(p: &Pad, settings: &Settings) -> [f32; 2] {
    sticks(p, settings)[1]
}

/// Whether the wheel of emotes chooses with this while it is open.
fn chooses(press: Press) -> bool {
    use KeyCode::*;
    match press {
        Press::Key(k) => matches!(
            k,
            Digit1 | Digit2 | Digit3 | Digit4 | Digit5 | Digit6 | Digit7 | Digit8
                | Numpad1 | Numpad2 | Numpad3 | Numpad4 | Numpad5 | Numpad6 | Numpad7 | Numpad8
        ),
        Press::Button(b) => (wheel::D_PAD..wheel::D_PAD + 4).contains(&b),
        Press::Axis(..) => false,
    }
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
    /// The wheel of emotes is open: numbers, the D-pad, the mouse and the stick that looks around
    /// choose from it, and nothing else. See `emotes`.
    pub picking: bool,
    /// Cross on the wheel or A on a gamepad went down.
    pub confirm: bool,
    pub device: Device,
    /// Buttons held in the last frame.
    before: Vec<usize>,
    /// How far every action is pressed on each device, 0..1.
    now: [[f32; Action::ALL.len()]; 3],
    /// Pressed in this frame, on any of them.
    new: [bool; Action::ALL.len()],
    /// Where the steering wheel is, to the right, as the player set it up.
    turn: f32,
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
            picking: false,
            confirm: false,
            device: Device::default(),
            before: Vec::new(),
            now: [[0.0; Action::ALL.len()]; 3],
            new: [false; Action::ALL.len()],
            turn: 0.0,
            pedals: Pedals::default(),
            link: use_wheel.then(Wheel::start),
        }
    }

    /// Nobody is there, so what the mouse does is for somebody else's window.
    pub fn is_unattended(&self) -> bool {
        self.link.is_none()
    }

    /// How far something is pressed on one device, 0..1.
    pub fn on(&self, device: Device, action: Action) -> f32 {
        self.now[device as usize][action.index()]
    }

    /// The same on whichever has it pressed the most.
    pub fn amount(&self, action: Action) -> f32 {
        DEVICES.map(|d| self.on(d, action)).into_iter().fold(0.0, f32::max)
    }

    pub fn holds(&self, action: Action) -> bool {
        self.amount(action) > 0.5
    }

    /// It went down in this frame.
    pub fn newly(&self, action: Action) -> bool {
        self.new[action.index()]
    }

    /// Sorts what is pressed by what the player wants it to do.
    fn sort(&mut self, keys: &ButtonInput<KeyCode>, settings: &Settings) {
        // Whoever drives with the keyboard is not held back by a foot, or a book, resting
        // on a pedal.
        let mut pedals = self.pedals.read(&self.wheel.axes);
        let walks = [Action::Gas, Action::Brake].map(|a| settings.bound(Device::Keyboard, a));
        if walks.iter().flatten().flatten().any(|p| matches!(p, Press::Key(k) if keys.pressed(*k))) {
            pedals = [[0.0; 2]; AXES];
        }
        // Alt+Tab leaves the game, it does not change the view.
        let leaves = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight, KeyCode::SuperLeft, KeyCode::SuperRight]);
        let before = std::mem::replace(&mut self.now, [[0.0; Action::ALL.len()]; 3]);
        self.new = [false; Action::ALL.len()];
        for device in DEVICES {
            for action in Action::ALL {
                let (d, a) = (device as usize, action.index());
                for press in settings.bound(device, action).into_iter().flatten() {
                    if !settings.binds.counts(device, settings.behind(device, action), press, settings.manual) {
                        continue;
                    }
                    if self.picking && action != Action::Emote && chooses(press) {
                        continue;
                    }
                    let (much, new) = match press {
                        Press::Key(KeyCode::Tab) if leaves => (0.0, false),
                        Press::Key(k) => (f32::from(keys.pressed(k)), keys.just_pressed(k)),
                        Press::Button(b) => {
                            let held = self.wheel.buttons.contains(&b);
                            (f32::from(held), held && !self.before.contains(&b))
                        }
                        Press::Axis(axis, up) => {
                            let much = match device {
                                // The sticks need a little room in the middle.
                                Device::Gamepad if axis < 4 => ((pad_axis(&self.pad, axis, up) - 0.12) / 0.85).clamp(0.0, 1.0),
                                Device::Gamepad => pad_axis(&self.pad, axis, up),
                                // See `turn`.
                                _ if action == Action::Right => 0.0,
                                _ => pedals.get(usize::from(axis)).map_or(0.0, |p| p[usize::from(up)]),
                            };
                            (much, much > 0.5 && before[d][a] <= 0.5)
                        }
                    };
                    self.now[d][a] = self.now[d][a].max(much);
                    self.new[a] |= new;
                }
            }
        }
        let steers = settings.bound(Device::Wheel, Action::Right).into_iter().flatten().next();
        self.turn = steers.map_or(0.0, |press| match press {
            Press::Axis(0, up) => if up { self.wheel.steering_deg } else { -self.wheel.steering_deg },
            Press::Axis(axis, up) => {
                let at = self.wheel.axes.get(usize::from(axis)).copied().unwrap_or(0.0) * WHEEL_RANGE.1;
                if up { at } else { -at }
            }
            _ => 0.0,
        });
    }

    /// Steering with keys and buttons to either side, and with a stick.
    fn steering(&self, settings: &Settings) -> (bool, bool, f32) {
        let mut stick = 0.0;
        let mut side = |action: Action, sign: f32| {
            let mut pressed = self.on(Device::Keyboard, action) > 0.5;
            for press in settings.bound(Device::Gamepad, action).into_iter().flatten() {
                match press {
                    Press::Axis(axis, up) => stick += sign * pad_axis(&self.pad, axis, up),
                    Press::Button(b) => pressed |= self.wheel.buttons.contains(&b),
                    Press::Key(_) => {}
                }
            }
            pressed
        };
        let (left, right) = (side(Action::Left, -1.0), side(Action::Right, 1.0));
        (left, right, stick)
    }
}

/// The pedals, by axis number and direction. One that reads as pressed when it is not would
/// hold the car on the brake, so each only counts once it has been seen released.
#[derive(Default)]
struct Pedals {
    trusted: [[bool; 2]; AXES],
}

impl Pedals {
    /// How far each axis is pressed, 0..1, if that is down and if it is up.
    fn read(&mut self, axes: &[f32]) -> [[f32; 2]; AXES] {
        std::array::from_fn(|i| {
            // They rest at +1 and read -1 when pressed. Ignore the first few percent.
            let Some(v) = axes.get(i) else {
                self.trusted[i] = [false; 2];
                return [0.0; 2];
            };
            std::array::from_fn(|up| {
                let v = if up == 1 { -v } else { *v };
                let pressed = (((1.0 - v) / 2.0 - 0.04) / 0.9).clamp(0.0, 1.0);
                self.trusted[i][up] |= pressed < 0.05;
                if self.trusted[i][up] { pressed } else { 0.0 }
            })
        })
    }
}

pub fn read(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    mut game: ResMut<Game>,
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
    c.sort(&keys, &settings);
    let pressed = |b: usize| c.wheel.buttons.contains(&b) && !c.before.contains(&b);
    if !game.hands_off {
        let before = settings.wheel_strength;
        if c.newly(Action::Stronger) {
            settings.wheel_strength = (settings.wheel_strength + 0.05).min(MAX_FORCE);
        }
        if c.newly(Action::Softer) {
            settings.wheel_strength = (settings.wheel_strength - 0.05).max(0.0);
        }
        if settings.wheel_strength != before {
            game.say(format!("WHEEL {:.0}%", settings.wheel_strength * 100.0), 1.0);
        }
        // Whoever is done with a hole of mini golf looks at the others with it: see `card`.
        if c.newly(Action::Camera) && !game.world.putt.is_some_and(|r| r.watching) {
            settings.view = settings.view.step(1);
        }
    }

    let (left, right, tilt) = c.steering(&settings);
    let has_wheel = c.wheel.device.is_some();

    // Whatever was used last steers.
    let tilt = stick(tilt);
    if left || right || c.pad.name.is_none() {
        c.pad_steers = None;
    } else if tilt != 0.0 && c.pad_steers.is_none() {
        c.pad_steers = Some(c.turn);
    } else if c.pad_steers.is_some_and(|from| (from - c.turn).abs() > 15.0) {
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
        c.raw.steer = (c.turn / settings.wheel_range).clamp(-1.0, 1.0);
    }

    // A key is all or nothing, but a foot takes a moment, and the tires need it.
    let key = c.on(Device::Keyboard, Action::Gas).max(f32::from(chat.gas));
    let rate = if key > 0.0 { 4.0 } else { 7.0 };
    let step = rate * time.delta_secs();
    c.key_gas += (key - c.key_gas).clamp(-step, step);
    let foot = c.on(Device::Wheel, Action::Gas).max(c.on(Device::Gamepad, Action::Gas));
    c.raw.throttle = foot.max(c.key_gas);
    c.raw.brake = c.amount(Action::Brake);
    c.raw.boost = c.holds(Action::Boost);
    c.raw.lob = c.holds(Action::Lob);
    c.raw.handbrake = c.holds(Action::Handbrake);
    let on_a_pedal = Action::ALL.into_iter().any(|a| {
        let axis = settings.bound(Device::Wheel, a).iter().flatten().any(|p| matches!(p, Press::Axis(..)));
        axis && c.on(Device::Wheel, a) > 0.3
    });
    c.confirm = pressed(CROSS) || pressed(pad::A);
    let new = |b: &&usize| !c.before.contains(b);
    if keys.get_just_pressed().next().is_some() {
        c.device = Device::Keyboard;
    } else if let Some(&b) = c.wheel.buttons.iter().find(new) {
        c.device = if b >= pad::FIRST { Device::Gamepad } else { Device::Wheel };
    } else if tilt != 0.0 || c.pad.triggers.iter().chain(&c.pad.left).chain(&c.pad.right).any(|v| v.abs() > 0.3) {
        c.device = Device::Gamepad;
    } else if on_a_pedal {
        c.device = Device::Wheel;
    }
    c.raw.manual = settings.manual;
    // A steering wheel points the front wheels directly. Thumbs and keys get as much as the
    // tires can use.
    let at_wheel = has_wheel && !left && !right && c.pad_steers.is_none();
    c.raw.raw_steering = at_wheel && settings.handling != Help::Relaxed;
    c.raw.help = settings.handling;
    c.raw.shift_up = c.newly(Action::GearUp);
    c.raw.shift_down = c.newly(Action::GearDown);
    c.raw.door = c.newly(Action::Door);
    // One press is one gear, or one way through a door: it waits here until the rules
    // have taken a step.
    let waiting = (c.drive.shift_up, c.drive.shift_down);
    let pressed_before = (c.drive.door, c.drive.jump);
    c.drive = if game.hands_off {
        Input::default()
    } else if game.world.foot.is_some() {
        // Forward is where the camera looks. Whoever sits at a wheel walks with the pedals.
        let [walk, _] = sticks(&c.pad, &settings);
        let ahead = (c.raw.throttle.max(0.0) - c.raw.brake - walk[1] * (1.0 - c.pad.triggers[1])).clamp(-1.0, 1.0);
        let aside = (f32::from(right) - f32::from(left) + walk[0]).clamp(-1.0, 1.0);
        let push = ahead.hypot(aside);
        let share = if push < 0.15 { 0.0 } else { 1.0 / push.max(1.0) };
        let (sin, cos) = c.orbit.x.sin_cos();
        Input {
            door: c.raw.door,
            walk: ((ahead * sin + aside * cos) * share, (ahead * cos - aside * sin) * share),
            run: c.holds(Action::Run),
            jump: c.newly(Action::Jump),
            fix: c.holds(Action::Fix),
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
        c.turn.to_radians()
    } else {
        c.drive.steer * 1.9
    };
    c.turned += (turned - c.turned) * (time.delta_secs() * 25.0).min(1.0);
    c.before.clone_from(&c.wheel.buttons);
}

/// Drag with the right mouse button to look around the car, tilt the stick that doesn't steer, or hold
/// a button to look left, right or back. The view returns by itself while driving.
pub fn look_around(
    mouse: Res<ButtonInput<MouseButton>>,
    moved: Res<AccumulatedMouseMotion>,
    time: Res<Time<Real>>,
    game: Res<Game>,
    settings: Res<Settings>,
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
    // At the end it is for the buttons.
    let walks = on_foot.is_some() && game.finale.is_none() && !game.hands_off && !game.bot && c.link.is_some();
    let drag = (mouse.pressed(MouseButton::Right) || walks) && !game.hands_off;
    // Held in place, so a long drag never runs into the edge of the screen.
    let grab = if drag { CursorGrabMode::Locked } else { CursorGrabMode::None };
    if cursor.grab_mode != grab {
        cursor.grab_mode = grab;
        cursor.visible = !drag;
    }
    let looks = |a: Action| !game.hands_off && c.holds(a);
    let side = f32::from(looks(Action::LookRight)) - f32::from(looks(Action::LookLeft));
    let way = if looks(Action::LookBack) { Some(PI - side * 0.8) } else { (side != 0.0).then_some(side * 1.4) };
    let tilt = if game.hands_off || c.picking { Vec2::ZERO } else { Vec2::from(sticks(&c.pad, &settings)[1].map(stick)) };
    c.settled += dt;
    let moved = if c.picking { Vec2::ZERO } else { moved.delta };
    if on_foot.is_some() {
        c.glance = Vec2::ZERO;
        let mut by = tilt * Vec2::new(2.9, -1.9) * dt + Vec2::new(side * 2.4 * dt, 0.0);
        if drag {
            by += moved * Vec2::new(0.0028, -0.0022);
        }
        c.orbit = Vec2::new(wrap(c.orbit.x + by.x), (c.orbit.y + by.y).clamp(-1.1, 0.5));
    } else if drag {
        let turned = c.glance + moved * Vec2::new(0.005, 0.004);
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
        effect: if c.pad_steers.is_some() { Effect::Off } else { felt.smooth(effect(&game, &c.raw, &settings), time.delta_secs()) },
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
    middle: f32,
}

impl Felt {
    /// Follows within a few hundredths of a second. Letting go is not delayed.
    fn smooth(&mut self, effect: Effect, dt: f32) -> Effect {
        let Effect::Drive { stiffness, vibration, center, middle } = effect else {
            *self = Self::default();
            return effect;
        };
        let share = 1.0 - (-dt / 0.025).exp();
        self.center += (center - self.center) * share;
        self.stiffness += (stiffness - self.stiffness) * share;
        self.middle += (middle - self.middle) * share;
        Effect::Drive { stiffness: self.stiffness, vibration, center: self.center, middle: self.middle }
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
    let (rests, now) = if car.kind.is_bike() {
        // Handlebars ask for a lean, and push back against it until the bike is upright.
        (0.0, input.steer * range)
    } else {
        (at(goes.signum() * (goes.abs() - STRAIGHT).max(0.0)), at(car.steered))
    };
    let off = (rests - now).abs();
    // Close to the middle the two cancel out, and it is as stiff as it gets.
    let stiffness = if off < 3.0 { 1.0 } else { (70.0 * ALIGN * car.align.abs() / off).min(1.0) };
    // The wheel crate pulls no further round than this. Hands that are past it already, on
    // the way to where the tires want them, are left alone instead of being pulled back.
    let past = if rests.abs() > FURTHEST { ((FURTHEST - now * rests.signum()) / 20.0).clamp(0.0, 1.0) } else { 1.0 };
    (rests.clamp(-FURTHEST, FURTHEST), stiffness * past)
}

fn effect(game: &Game, input: &Input, settings: &Settings) -> Effect {
    let w = &game.world;
    // A menu, a pause, the bot or another window in front always means no force.
    if game.paused || game.hands_off || game.bot || w.phase == Phase::Done || w.foot.is_some() {
        Effect::Off
    } else if w.crashed > 0.0 {
        // Lets the crash jolt play out with no steering pull.
        Effect::Drive { stiffness: 0.0, vibration: 0.0, center: 0.0, middle: 0.0 }
    } else {
        // Next to nothing at parking speed, where only the spring to the middle is left.
        let weight = 0.15 + 0.85 * (w.car.speed.abs() / 45.0).min(1.0);
        let (rests, stiffness) = aligning(&w.car, input, w.weather, settings.wheel_range);
        // In a slide the wheel belongs in the countersteer, so the spring lets it go there. A tight turn at
        // walking pace looks the same to the tires, but isn't one.
        let slides = ((rests.abs() - 5.0) / 25.0).clamp(0.0, 1.0) * ((w.car.speed.abs() - 8.0) / 8.0).clamp(0.0, 1.0);
        Effect::Drive {
            stiffness: weight * stiffness,
            // Flat tires and bent steering tug at it as well. This only moves where it wants
            // to be: how hard it may pull is up to the limiter, as always.
            center: (rests + w.car.damage.tug(w.harm) * TUG).clamp(-FURTHEST, FURTHEST),
            middle: settings.wheel_centering * (1.0 - slides),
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
            effect(&g, &Input { raw_steering: true, ..Input::default() }, &default())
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

    /// Holds a wheel like a G29 turned for a tenth of a second, and lets go. Its widest angle, in degrees, in the
    /// last seconds of six, and how far the car slides then.
    fn let_go(kind: sim::CarKind, speed: f32, gear: i8, from: f32, strength: f32) -> (f32, f32) {
        let settings = Settings { wheel_range: 180.0, wheel_centering: 1.0, ..default() };
        let mut g = Game::new(default(), default(), false);
        g.world = sim::World::with_mode(1, 100_000.0, sim::Mode::Race).with_car(kind);
        (g.hands_off, g.world.phase) = (false, Phase::Playing);
        (g.world.car.s, g.world.car.speed, g.world.car.gear) = (700.0, speed, gear);
        let (mut felt, mut limiter) = (Felt::default(), wheel::limiter::Limiter::new(true));
        // Degrees and degrees a second.
        let (mut angle, mut rate, mut widest) = (from, 0.0_f32, 0.0_f32);
        for frame in 0..360 {
            g.world.car.x = 0.0;
            if speed < 20.0 {
                g.world.car.speed = speed;
            }
            if frame < 6 {
                (angle, rate) = (from, 0.0);
            }
            let input = Input {
                raw_steering: true,
                steer: (angle / settings.wheel_range).clamp(-1.0, 1.0),
                throttle: 0.4,
                ..default()
            };
            for _ in 0..4 {
                g.world.step(input, &mut Vec::new());
            }
            let Effect::Drive { stiffness, center, middle, .. } = felt.smooth(effect(&g, &input, &settings), 1.0 / 60.0)
            else {
                panic!()
            };
            for _ in 0..8 {
                let dt = 1.0 / 480.0;
                let pull = wheel::pull(stiffness, center, middle, angle, rate).clamp(-1.0, 1.0);
                let force = limiter.step(Some(pull * strength), rate, dt);
                let rubs = 0.12 * (rate / 5.0).clamp(-1.0, 1.0);
                rate += ((force * 2.1 - rubs) / 0.035).to_degrees() * dt;
                angle += rate * dt;
            }
            if frame > 240 {
                widest = widest.max(angle.abs());
            }
        }
        (widest, g.world.car.drift.abs())
    }

    /// It has to come to rest, and not swing up, however strong the wheel is set.
    #[test]
    fn a_wheel_let_go_of_calms_down() {
        for strength in [0.4, 0.7, 1.0] {
            let (car, bike) = (sim::CarKind::default(), sim::CarKind::Scooter);
            for (kind, speed, gear, from) in [
                (car, 45.0, 5, 40.0), (car, 67.0, 5, 40.0), (car, 85.0, 5, 20.0), (car, 5.0, 1, 90.0),
                (bike, 20.0, 1, 40.0), (bike, 45.0, 1, 40.0), (bike, 60.0, 1, 30.0), (bike, 5.0, 1, 90.0),
            ] {
                let (widest, drift) = let_go(kind, speed, gear, from, strength);
                println!("{strength} {kind:?} at {speed}: {widest}");
                let calm = if speed < 20.0 { 8.0 } else { from * 0.5 };
                assert!(widest < calm && drift < 0.1, "at {speed} m/s and {strength} it is still at {widest} degrees");
            }
        }
    }
}
