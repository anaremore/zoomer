//! Steering wheel input and force feedback on a dedicated thread.
//!
//! The game sends a [`Command`] every frame. If commands stop arriving, the
//! thread cuts the force by itself, so a frozen game can't leave the motor on.

pub mod limiter;
pub mod rumble;
mod sdl;

use std::{
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use limiter::Limiter;

pub use sdl::day_here;

const TICK: Duration = Duration::from_millis(2);
/// Force is cut when the game has been silent for this long.
pub const WATCHDOG: Duration = Duration::from_millis(150);
/// The G29 turns 900 degrees lock to lock.
const HALF_ROTATION_DEG: f32 = 450.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Effect {
    #[default]
    Off,
    /// Steady push. +1 is right, -1 is left.
    Push(f32),
    /// Pulls toward center, with damping. Needs a confirmed force direction.
    Center,
    /// Light 30 Hz vibration, to check that rapid updates feel smooth.
    Texture,
    /// Driving feel: a pull toward `center` (degrees) plus road vibration. `middle` is a
    /// spring that brings the wheel back to straight at any speed. All but `center` are 0..1.
    Drive { stiffness: f32, vibration: f32, center: f32, middle: f32 },
}

/// What `Effect::Drive` asks for without the shaking, -1..1, for a wheel turned to `deg` that
/// turns at `speed` degrees per second.
pub fn pull(stiffness: f32, center: f32, middle: f32, deg: f32, speed: f32) -> f32 {
    let tires = ((center.clamp(-90.0, 90.0) - deg) / 70.0 * stiffness.clamp(0.0, 1.0)).clamp(-1.0, 1.0);
    // At its strongest early on: a wheel rubs, and a soft pull would leave it standing there.
    let spring = (-deg / 20.0).clamp(-1.0, 1.0) * middle.clamp(0.0, 1.0);
    let damping = (-speed / 900.0).clamp(-0.5, 0.5);
    (tires + spring).clamp(-1.0, 1.0) + damping
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Command {
    pub effect: Effect,
    /// Fraction of full motor strength. Always limited by the `limiter`.
    pub strength: f32,
    /// SDL's directions name where a force comes from, so a G29 needs this on
    /// for positive to mean "push right".
    pub invert: bool,
    /// Change `kick_id` to play one short jolt of size `kick` (0..1).
    pub kick_id: u32,
    pub kick: f32,
    /// How strongly a gamepad shakes with the jolts and the hum, 0..1. 0 is not at all.
    pub rumble: f32,
    /// What a gamepad's heavy and light motor do between the jolts, 0..1.
    pub hum: [f32; 2],
}

/// What is written on the buttons of a gamepad.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    Xbox,
    PlayStation,
    Nintendo,
}

/// What is written on the buttons of a wheel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rim {
    /// A G29, or a G923 for PlayStation.
    #[default]
    PlayStation,
    /// A G920, or a G923 for Xbox. Their buttons have the numbers of what is in the same place, or
    /// good for the same, on a G29: see `as_on_a_g29`.
    Xbox,
    /// Nobody can tell.
    Other,
}

/// The Xbox wheels count their buttons in another order, and have no R2 and L2. So RSB and LSB,
/// which are where the thumbs are, become those, Menu becomes Options and View becomes R3.
fn as_on_a_g29(button: usize) -> usize {
    // A, B, X, Y, the paddles, Menu, View, RSB, LSB, Xbox, the gears R and 1 to 6, plus, minus, dial.
    const ORDER: [usize; 23] = [0, 2, 1, 3, 4, 5, 9, 10, 6, 7, 24, 18, 12, 13, 14, 15, 16, 17, 19, 20, 21, 22, 23];
    // Whatever else there is stays out of the way of these.
    ORDER.get(button).copied().unwrap_or(button + 10)
}

/// A gamepad, laid out like an Xbox controller.
#[derive(Clone, Debug, Default)]
pub struct Pad {
    pub name: Option<String>,
    pub style: Style,
    /// Right and down are positive, -1..1.
    pub left: [f32; 2],
    pub right: [f32; 2],
    /// Left and right, 0..1.
    pub triggers: [f32; 2],
    /// Held buttons, by SDL's number.
    pub buttons: Vec<usize>,
}

/// Up on the directional pad, then right, down and left.
pub const D_PAD: usize = 100;

#[derive(Clone, Debug, Default)]
pub struct Telemetry {
    pub device: Option<String>,
    pub rim: Rim,
    pub force_feedback: bool,
    pub error: Option<String>,
    pub steering_deg: f32,
    pub axes: Vec<f32>,
    pub buttons: Vec<usize>,
    pub force: f32,
    pub loop_hz: f32,
    /// Time spent in one force update call, over the last second.
    pub update_ms_avg: f32,
    pub update_ms_max: f32,
    pub updates_per_sec: u32,
    pub watchdog_tripped: bool,
}

struct Shared {
    command: Mutex<(Command, Option<Instant>)>,
    telemetry: Mutex<Telemetry>,
    pad: Mutex<Pad>,
    quit: AtomicBool,
}

pub struct Wheel {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Wheel {
    pub fn start() -> Self {
        let shared = Arc::new(Shared {
            command: Mutex::new((Command::default(), None)),
            telemetry: Mutex::default(),
            pad: Mutex::default(),
            quit: AtomicBool::new(false),
        });
        let s = shared.clone();
        let thread = std::thread::Builder::new()
            .name("wheel".into())
            .spawn(move || {
                if let Err(e) = run(&s) {
                    lock(&s.telemetry).error = Some(e);
                }
            })
            .expect("spawn wheel thread");
        Self { shared, thread: Some(thread) }
    }

    /// Call every frame, even when nothing changed: it also feeds the watchdog.
    pub fn send(&self, command: Command) {
        *lock(&self.shared.command) = (command, Some(Instant::now()));
    }

    pub fn telemetry(&self) -> Telemetry {
        lock(&self.shared.telemetry).clone()
    }

    pub fn pad(&self) -> Pad {
        lock(&self.shared.pad).clone()
    }
}

impl Drop for Wheel {
    fn drop(&mut self) {
        self.shared.quit.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Keeps a gamepad open whenever one is plugged in.
struct Pads<'a> {
    sdl: &'a sdl::Sdl,
    open: Option<sdl::Gamepad<'a>>,
    looked: Option<Instant>,
    rumble: rumble::Rumble,
}

impl Pads<'_> {
    /// Call after `Sdl::update`.
    fn poll(&mut self, shared: &Shared) {
        if self.open.as_ref().is_some_and(|p| !p.connected()) {
            self.open = None;
            *lock(&shared.pad) = Pad::default();
        }
        if self.open.is_none() && self.looked.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.looked = Some(Instant::now());
            self.open = self.sdl.open_gamepad();
        }
        let (command, heard) = *lock(&shared.command);
        let quiet = heard.is_none_or(|t| t.elapsed() > WATCHDOG);
        let motors = self.rumble.step(&command, quiet, Instant::now());
        if let Some(pad) = &self.open {
            *lock(&shared.pad) = pad.read();
            if let Some(motors) = motors {
                pad.rumble(motors, rumble::LASTS);
            }
        }
    }
}

fn run(shared: &Shared) -> Result<(), String> {
    let sdl = sdl::Sdl::init()?;
    let mut pads = Pads { sdl: &sdl, open: None, looked: None, rumble: rumble::Rumble::default() };
    while !shared.quit.load(Ordering::Relaxed) {
        sdl.update();
        match sdl.open_wheel() {
            Ok(Some(mut device)) => {
                *lock(&shared.telemetry) = Telemetry {
                    device: Some(device.name.clone()),
                    force_feedback: device.has_force_feedback(),
                    error: device.haptic_error.clone(),
                    ..Default::default()
                };
                let result = drive(shared, &sdl, &mut device, &mut pads);
                *lock(&shared.telemetry) =
                    Telemetry { error: result.err(), ..Default::default() };
            }
            Ok(None) => {}
            Err(e) => lock(&shared.telemetry).error = Some(e),
        }
        // Look for a wheel twice a second, and read the gamepad all along.
        let looked = Instant::now();
        while looked.elapsed() < Duration::from_millis(500) && !shared.quit.load(Ordering::Relaxed) {
            sdl.update();
            pads.poll(shared);
            std::thread::sleep(TICK);
        }
    }
    Ok(())
}

/// Runs until the wheel is unplugged or the game quits. Dropping the device
/// stops every effect, including when this returns early or panics.
fn drive(
    shared: &Shared,
    sdl: &sdl::Sdl,
    device: &mut sdl::Device,
    pads: &mut Pads,
) -> Result<(), String> {
    let mut limiter = Limiter::new(device.rim != Rim::Other);
    let mut last = Instant::now();
    let mut last_deg = device.axis(0) * HALF_ROTATION_DEG;
    let mut speed = 0.0_f32;
    let mut phase = 0.0_f32;
    let mut sent = 0.0_f32;
    let mut kick_id = lock(&shared.command).0.kick_id;
    let (mut kick, mut kick_age) = (0.0_f32, 1.0_f32);
    let (mut ticks, mut updates, mut spent, mut worst) =
        (0u32, 0u32, Duration::ZERO, Duration::ZERO);
    let mut window = Instant::now();

    while !shared.quit.load(Ordering::Relaxed) {
        let now = Instant::now();
        let dt = (now - last).as_secs_f32().max(1e-4);
        last = now;

        sdl.update();
        if !device.connected() {
            return Err("Wheel disconnected".into());
        }
        pads.poll(shared);
        let deg = device.axis(0) * HALF_ROTATION_DEG;
        speed += ((deg - last_deg) / dt - speed) * (dt / 0.02).min(1.0);
        last_deg = deg;

        let (command, heard) = *lock(&shared.command);
        let stale = heard.is_some_and(|t| t.elapsed() > WATCHDOG);
        let strength = command.strength.clamp(0.0, 1.0);
        phase = (phase + dt * 30.0 * std::f32::consts::TAU) % std::f32::consts::TAU;
        if command.kick_id != kick_id {
            kick_id = command.kick_id;
            (kick, kick_age) = (command.kick.clamp(0.0, 1.0), 0.0);
        }
        kick_age += dt;
        // A 22 Hz shake that dies away in about a fifth of a second.
        let jolt = if kick_age < 0.4 {
            kick * (kick_age * 22.0 * std::f32::consts::TAU).sin() * (-kick_age * 12.0).exp()
        } else {
            0.0
        };
        let request = match command.effect {
            _ if stale || heard.is_none() => None,
            Effect::Off => None,
            Effect::Push(direction) => Some(direction.clamp(-1.0, 1.0) * strength),
            Effect::Center => {
                Some((-deg / 60.0 - speed / 600.0).clamp(-1.0, 1.0) * strength)
            }
            Effect::Texture => Some(phase.sin() * strength * 0.5),
            Effect::Drive { stiffness, vibration, center, middle } => {
                let shake = phase.sin() * vibration.clamp(0.0, 1.0) * 0.4;
                Some((pull(stiffness, center, middle, deg, speed) + shake + jolt * 1.5).clamp(-1.0, 1.0) * strength)
            }
        };
        let force = limiter.step(request, speed, dt);

        if force != sent && device.has_force_feedback() {
            let before = Instant::now();
            device.set_force(if command.invert { -force } else { force })?;
            let took = before.elapsed();
            spent += took;
            worst = worst.max(took);
            updates += 1;
            sent = force;
        }

        ticks += 1;
        {
            let mut t = lock(&shared.telemetry);
            t.steering_deg = deg;
            t.axes = device.axes();
            t.rim = device.rim;
            t.buttons = device.buttons();
            t.force = force;
            t.watchdog_tripped = stale;
            let elapsed = window.elapsed().as_secs_f32();
            if elapsed >= 1.0 {
                t.loop_hz = ticks as f32 / elapsed;
                t.updates_per_sec = updates;
                t.update_ms_avg = spent.as_secs_f32() * 1000.0 / updates.max(1) as f32;
                t.update_ms_max = worst.as_secs_f32() * 1000.0;
                (ticks, updates, spent, worst) = (0, 0, Duration::ZERO, Duration::ZERO);
                window = Instant::now();
            }
        }
        std::thread::sleep(TICK.saturating_sub(now.elapsed()));
    }
    Ok(())
}
