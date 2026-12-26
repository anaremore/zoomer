//! The only unsafe code: a thin wrapper over SDL3's joystick and haptic APIs.
//! Everything here must stay on the thread that called [`Sdl::init`].

use std::{ffi::CStr, marker::PhantomData, ptr};

use sdl3_sys::everything::*;

use crate::Rim;

const LOGITECH: u16 = 0x046d;

fn error(what: &str) -> String {
    let msg = unsafe { CStr::from_ptr(SDL_GetError()) }.to_string_lossy();
    format!("{what}: {msg}")
}

/// Days since 1970 as the calendar on the wall here has them, so that a new one begins at midnight.
/// This one may be called on any thread, and before `init`.
pub fn day_here() -> u32 {
    let (mut now, mut date) = (SDL_Time::default(), SDL_DateTime::default());
    let known = unsafe { SDL_GetCurrentTime(&mut now) && SDL_TimeToDateTime(now, &mut date, true) };
    let here = if known { i64::from(date.utc_offset) } else { 0 };
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    ((seconds + here) / 86_400).max(0) as u32
}

/// `PhantomData<*mut ()>` keeps this from being sent to another thread.
pub struct Sdl(PhantomData<*mut ()>);

impl Sdl {
    pub fn init() -> Result<Self, String> {
        unsafe {
            // The window belongs to Bevy, so SDL never has keyboard focus.
            SDL_SetHint(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, c"1".as_ptr());
            SDL_SetHint(SDL_HINT_JOYSTICK_THREAD, c"1".as_ptr());
            // Else SDL catches Ctrl+C and `kill`, and nobody here asks it about them.
            SDL_SetHint(SDL_HINT_NO_SIGNAL_HANDLERS, c"1".as_ptr());
            // On Windows use Logitech's DirectInput driver rather than SDL's own.
            #[cfg(windows)]
            SDL_SetHint(SDL_HINT_JOYSTICK_HIDAPI_LG4FF, c"0".as_ptr());
            if !SDL_Init(SDL_INIT_GAMEPAD | SDL_INIT_HAPTIC) {
                return Err(error("SDL failed to start"));
            }
        }
        Ok(Self(PhantomData))
    }

    pub fn update(&self) {
        unsafe { SDL_UpdateGamepads() }
    }

    /// Opens the first gamepad there is.
    pub fn open_gamepad(&self) -> Option<Gamepad<'_>> {
        unsafe {
            let mut count = 0;
            let ids = SDL_GetGamepads(&mut count);
            if ids.is_null() {
                return None;
            }
            let id = std::slice::from_raw_parts(ids, count as usize)
                .iter()
                .copied()
                // Some wheels can pass for a gamepad. The other code looks after those.
                .find(|&id| !is_wheel(id));
            SDL_free(ids.cast());
            let pad = SDL_OpenGamepad(id?);
            if pad.is_null() {
                return None;
            }
            let name = SDL_GetGamepadName(pad);
            let name = if name.is_null() {
                "Gamepad".into()
            } else {
                CStr::from_ptr(name).to_string_lossy().into_owned()
            };
            Some(Gamepad { name, pad, _sdl: PhantomData })
        }
    }

    /// Opens the first wheel, or `None` if there isn't one.
    pub fn open_wheel(&self) -> Result<Option<Device<'_>>, String> {
        unsafe {
            let mut count = 0;
            let ids = SDL_GetJoysticks(&mut count);
            if ids.is_null() {
                return Err(error("Could not list controllers"));
            }
            let id = std::slice::from_raw_parts(ids, count as usize)
                .iter()
                .copied()
                .find(|&id| is_wheel(id));
            SDL_free(ids.cast());
            let Some(id) = id else { return Ok(None) };

            let joystick = SDL_OpenJoystick(id);
            if joystick.is_null() {
                return Err(error("Could not open the wheel"));
            }
            let name = SDL_GetJoystickName(joystick);
            let name = if name.is_null() {
                "Unnamed wheel".into()
            } else {
                CStr::from_ptr(name).to_string_lossy().into_owned()
            };
            let mut device = Device {
                name,
                rim: match (SDL_GetJoystickVendor(joystick), SDL_GetJoystickProduct(joystick)) {
                    (LOGITECH, 0xc24f | 0xc266 | 0xc267) => Rim::PlayStation,
                    (LOGITECH, 0xc262 | 0xc26e) => Rim::Xbox,
                    _ => Rim::Other,
                },
                joystick,
                haptic: ptr::null_mut(),
                effect: SDL_HapticEffectID(-1),
                haptic_error: None,
                _sdl: PhantomData,
            };
            device.haptic_error = device.open_haptic().err();
            Ok(Some(device))
        }
    }
}

impl Drop for Sdl {
    fn drop(&mut self) {
        unsafe { SDL_Quit() }
    }
}

fn is_wheel(id: SDL_JoystickID) -> bool {
    unsafe {
        SDL_GetJoystickTypeForID(id) == SDL_JOYSTICK_TYPE_WHEEL
            || (SDL_GetJoystickVendorForID(id) == LOGITECH
                && SDL_GetJoystickProductForID(id) == 0xc24f)
    }
}

pub struct Gamepad<'a> {
    name: String,
    pad: *mut SDL_Gamepad,
    _sdl: PhantomData<&'a Sdl>,
}

impl Gamepad<'_> {
    pub fn connected(&self) -> bool {
        unsafe { SDL_GamepadConnected(self.pad) }
    }

    pub fn read(&self) -> crate::Pad {
        let axis = |axis: SDL_GamepadAxis| {
            (unsafe { SDL_GetGamepadAxis(self.pad, axis) } as f32 / 32767.0).max(-1.0)
        };
        crate::Pad {
            name: Some(self.name.clone()),
            style: match unsafe { SDL_GetGamepadType(self.pad) } {
                SDL_GAMEPAD_TYPE_PS3 | SDL_GAMEPAD_TYPE_PS4 | SDL_GAMEPAD_TYPE_PS5 => crate::Style::PlayStation,
                SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_PRO
                | SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_JOYCON_LEFT
                | SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_JOYCON_RIGHT
                | SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_JOYCON_PAIR => crate::Style::Nintendo,
                _ => crate::Style::Xbox,
            },
            left: [axis(SDL_GAMEPAD_AXIS_LEFTX), axis(SDL_GAMEPAD_AXIS_LEFTY)],
            right: [axis(SDL_GAMEPAD_AXIS_RIGHTX), axis(SDL_GAMEPAD_AXIS_RIGHTY)],
            // A resting finger is not a foot on the gas, and a worn trigger doesn't drag the brake.
            triggers: [SDL_GAMEPAD_AXIS_LEFT_TRIGGER, SDL_GAMEPAD_AXIS_RIGHT_TRIGGER]
                .map(|a| ((axis(a) - 0.08) / 0.89).clamp(0.0, 1.0)),
            buttons: (0..SDL_GAMEPAD_BUTTON_COUNT.0)
                .filter(|&b| unsafe { SDL_GetGamepadButton(self.pad, SDL_GamepadButton(b)) })
                .map(|b| b as usize)
                .collect(),
        }
    }

    /// The heavy and the light motor, 0..1. They stop by themselves after a while.
    pub fn rumble(&self, motors: [f32; 2], lasts: std::time::Duration) {
        let [low, high] = motors.map(|m| (m.clamp(0.0, 1.0) * 65535.0) as u16);
        unsafe { SDL_RumbleGamepad(self.pad, low, high, lasts.as_millis() as u32) };
    }
}

impl Drop for Gamepad<'_> {
    fn drop(&mut self) {
        unsafe {
            SDL_RumbleGamepad(self.pad, 0, 0, 0);
            SDL_CloseGamepad(self.pad)
        }
    }
}

pub struct Device<'a> {
    pub name: String,
    pub rim: Rim,
    pub haptic_error: Option<String>,
    joystick: *mut SDL_Joystick,
    haptic: *mut SDL_Haptic,
    effect: SDL_HapticEffectID,
    _sdl: PhantomData<&'a Sdl>,
}

fn constant(level: f32) -> SDL_HapticEffect {
    let mut direction: SDL_HapticDirection = unsafe { std::mem::zeroed() };
    direction.r#type = SDL_HAPTIC_CARTESIAN;
    direction.dir[0] = 1;
    let mut constant: SDL_HapticConstant = unsafe { std::mem::zeroed() };
    constant.r#type = SDL_HAPTIC_CONSTANT;
    constant.direction = direction;
    constant.length = SDL_HAPTIC_INFINITY;
    constant.level = (level.clamp(-1.0, 1.0) * 32767.0) as i16;
    // Zeroed first so the unused bytes of the union are defined.
    let mut effect: SDL_HapticEffect = unsafe { std::mem::zeroed() };
    effect.constant = constant;
    effect
}

impl Device<'_> {
    unsafe fn open_haptic(&mut self) -> Result<(), String> {
        unsafe {
            self.haptic = SDL_OpenHapticFromJoystick(self.joystick);
            if self.haptic.is_null() {
                return Err(error("No force feedback"));
            }
            let features = SDL_GetHapticFeatures(self.haptic);
            if features & u32::from(SDL_HAPTIC_CONSTANT.0) == 0 {
                return Err("This wheel doesn't support constant force".into());
            }
            // We scale force ourselves, so the driver-side gain stays at full.
            if features & u32::from(SDL_HAPTIC_GAIN.0) != 0 {
                SDL_SetHapticGain(self.haptic, 100);
            }
            if features & u32::from(SDL_HAPTIC_AUTOCENTER.0) != 0 {
                SDL_SetHapticAutocenter(self.haptic, 0);
            }
            let effect = SDL_CreateHapticEffect(self.haptic, &constant(0.0));
            if effect.0 < 0 {
                return Err(error("Could not create the force effect"));
            }
            if !SDL_RunHapticEffect(self.haptic, effect, 1) {
                return Err(error("Could not start the force effect"));
            }
            self.effect = effect;
        }
        Ok(())
    }

    pub fn has_force_feedback(&self) -> bool {
        self.effect.0 >= 0
    }

    pub fn set_force(&mut self, force: f32) -> Result<(), String> {
        if unsafe { SDL_UpdateHapticEffect(self.haptic, self.effect, &constant(force)) } {
            Ok(())
        } else {
            Err(error("Force update failed"))
        }
    }

    pub fn connected(&self) -> bool {
        unsafe { SDL_JoystickConnected(self.joystick) }
    }

    /// -1..1
    pub fn axis(&self, index: i32) -> f32 {
        (unsafe { SDL_GetJoystickAxis(self.joystick, index) } as f32 / 32767.0).max(-1.0)
    }

    pub fn axes(&self) -> Vec<f32> {
        let n = unsafe { SDL_GetNumJoystickAxes(self.joystick) };
        (0..n)
            .map(|i| {
                // Nothing is reported until a pedal first moves, and G29 pedals
                // rest at +1. Without this they would read as half pressed.
                let mut initial = 0;
                let seen =
                    unsafe { SDL_GetJoystickAxisInitialState(self.joystick, i, &mut initial) };
                if seen || i == 0 { self.axis(i) } else { 1.0 }
            })
            .collect()
    }

    pub fn buttons(&self) -> Vec<usize> {
        let n = unsafe { SDL_GetNumJoystickButtons(self.joystick) };
        (0..n)
            .filter(|&i| unsafe { SDL_GetJoystickButton(self.joystick, i) })
            .map(|i| if self.rim == Rim::Xbox { crate::as_on_a_g29(i as usize) } else { i as usize })
            .chain(self.d_pad())
            .collect()
    }

    /// The directional pad, as buttons counting clockwise from `D_PAD` at the top.
    fn d_pad(&self) -> impl Iterator<Item = usize> {
        let held = if unsafe { SDL_GetNumJoystickHats(self.joystick) } > 0 {
            unsafe { SDL_GetJoystickHat(self.joystick, 0) as u32 }
        } else {
            0
        };
        // SDL's bits are up, right, down and left, from the lowest.
        (0..4).filter(move |i| held >> i & 1 == 1).map(|i| crate::D_PAD + i)
    }
}

impl Drop for Device<'_> {
    fn drop(&mut self) {
        unsafe {
            if !self.haptic.is_null() {
                if self.has_force_feedback() {
                    let _ = self.set_force(0.0);
                }
                SDL_StopHapticEffects(self.haptic);
                SDL_CloseHaptic(self.haptic);
            }
            SDL_CloseJoystick(self.joystick);
        }
    }
}
