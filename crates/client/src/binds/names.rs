//! What keys, buttons and axes are called on what the player holds.

use std::collections::HashMap;

use bevy::{
    input::keyboard::{Key, KeyCode, KeyboardInput},
    prelude::*,
};
use wheel::{Rim, Style};

use super::{Action, Press};
use crate::{
    input::{Controls, Device, pad},
    settings::Settings,
};

/// Keys that can be chosen. Esc and Enter belong to the menus.
pub const KEYS: [KeyCode; 91] = {
    use KeyCode::*;
    [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS,
        KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ, Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8,
        Digit9, Minus, Equal, BracketLeft, BracketRight, Backslash, Semicolon, Quote, Backquote, Comma, Period, Slash,
        IntlBackslash, Space, Tab, Backspace, CapsLock, ShiftLeft, ShiftRight, ControlLeft, ControlRight, AltLeft, AltRight,
        ArrowUp, ArrowDown, ArrowLeft, ArrowRight, Insert, Delete, Home, End, PageUp, PageDown, F1, F2, F3, F4, F5, F6, F7,
        F8, F9, F10, F11, F12, Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9,
        NumpadAdd,
    ]
};

/// What is printed on the keys, as far as it is known: a French keyboard has Z where others have W.
#[derive(Resource, Default)]
pub struct Labels(HashMap<KeyCode, char>);

impl Labels {
    /// Asks the system, where that is possible. Other systems tell it with every key.
    pub fn new() -> Self {
        Self(KEYS.into_iter().filter_map(|k| Some((k, layout::printed(k)?))).collect())
    }

    /// Whoever changes the layout, or uses a system that can't be asked, types the names in.
    pub fn learn(mut labels: ResMut<Labels>, mut typed: MessageReader<KeyboardInput>) {
        for key in typed.read() {
            let Key::Character(text) = &key.logical_key else { continue };
            let mut upper = text.chars().flat_map(char::to_uppercase);
            // With Shift a 1 is something else, but the key still says 1.
            if let (Some(c), None) = (upper.next(), upper.next())
                && c.is_alphabetic()
                && labels.0.get(&key.key_code) != Some(&c)
            {
                labels.0.insert(key.key_code, c);
            }
        }
    }

    fn key(&self, key: KeyCode) -> String {
        use KeyCode::*;
        if let Some(c) = self.0.get(&key) {
            return c.to_string();
        }
        let mac = cfg!(target_os = "macos");
        let name = match key {
            ShiftLeft => "Left Shift",
            ShiftRight => "Right Shift",
            ControlLeft => "Left Ctrl",
            ControlRight => "Right Ctrl",
            AltLeft if mac => "Left Option",
            AltRight if mac => "Right Option",
            AltLeft => "Left Alt",
            AltRight => "Right Alt",
            ArrowUp => "Up arrow",
            ArrowDown => "Down arrow",
            ArrowLeft => "Left arrow",
            ArrowRight => "Right arrow",
            PageUp => "Page Up",
            PageDown => "Page Down",
            CapsLock => "Caps Lock",
            Minus => "-",
            Equal => "=",
            BracketLeft => "[",
            BracketRight => "]",
            Backslash | IntlBackslash => "\\",
            Semicolon => ";",
            Quote => "'",
            Backquote => "`",
            Comma => ",",
            Period => ".",
            Slash => "/",
            NumpadAdd => "Num +",
            _ => {
                let name = format!("{key:?}");
                if let Some(digit) = name.strip_prefix("Numpad") {
                    return format!("Num {digit}");
                }
                return name.trim_start_matches("Key").trim_start_matches("Digit").into();
            }
        };
        name.into()
    }
}

/// The four round buttons, from the bottom clockwise... as SDL counts them: bottom, right, left, top.
fn face(style: Style, at: usize) -> &'static str {
    match style {
        Style::Xbox => ["A", "B", "X", "Y"][at],
        Style::PlayStation => ["Cross", "Circle", "Square", "Triangle"][at],
        Style::Nintendo => ["B", "A", "Y", "X"][at],
    }
}

fn pad_button(style: Style, button: usize) -> String {
    let pick = |xbox: &'static str, sony: &'static str, nintendo: &'static str| match style {
        Style::Xbox => xbox,
        Style::PlayStation => sony,
        Style::Nintendo => nintendo,
    };
    match button {
        pad::A..=pad::Y => face(style, button - pad::A),
        pad::BACK => pick("View", "Create", "Minus"),
        pad::MENU => pick("Menu", "Options", "Plus"),
        pad::LEFT_STICK => pick("Left stick click", "L3", "Left stick click"),
        pad::RIGHT_STICK => pick("Right stick click", "R3", "Right stick click"),
        pad::LB => pick("LB", "L1", "L"),
        pad::RB => pick("RB", "R1", "R"),
        pad::UP => "D-pad up",
        pad::DOWN => "D-pad down",
        pad::LEFT => "D-pad left",
        pad::RIGHT => "D-pad right",
        pad::SHARE => pick("Share", "Mute", "Capture"),
        216 => "Paddle 1",
        217 => "Paddle 2",
        218 => "Paddle 3",
        219 => "Paddle 4",
        pad::TOUCHPAD => "Touchpad",
        _ => return format!("Button {}", button - pad::FIRST),
    }
    .into()
}

fn pad_axis(style: Style, axis: u8, up: bool) -> &'static str {
    match (axis, up) {
        (0, false) => "Left stick left",
        (0, true) => "Left stick right",
        (1, false) => "Left stick up",
        (1, true) => "Left stick down",
        (2, false) => "Right stick left",
        (2, true) => "Right stick right",
        (3, false) => "Right stick up",
        (3, true) => "Right stick down",
        (4, _) => match style {
            Style::Xbox => "Left trigger",
            Style::PlayStation => "L2",
            Style::Nintendo => "ZL",
        },
        _ => match style {
            Style::Xbox => "Right trigger",
            Style::PlayStation => "R2",
            Style::Nintendo => "ZR",
        },
    }
}

fn wheel_button(rim: Rim, button: usize) -> String {
    if let Some(way @ 0..4) = button.checked_sub(wheel::D_PAD) {
        return format!("Arrow pad {}", ["up", "right", "down", "left"][way]);
    }
    let (sony, xbox) = match button {
        0 => ("Cross", "A"),
        1 => ("Square", "X"),
        2 => ("Circle", "B"),
        3 => ("Triangle", "Y"),
        4 => ("Right paddle", "Right paddle"),
        5 => ("Left paddle", "Left paddle"),
        6 => ("R2", "RSB"),
        7 => ("L2", "LSB"),
        8 => ("Share", ""),
        9 => ("Options", "Menu"),
        10 => ("R3", "View"),
        11 => ("L3", ""),
        19 => ("Plus", "Plus"),
        20 => ("Minus", "Minus"),
        21 => ("Dial right", "Dial right"),
        22 => ("Dial left", "Dial left"),
        23 => ("Dial button", "Dial button"),
        24 => ("PS button", "Xbox button"),
        _ => ("", ""),
    };
    match rim {
        Rim::PlayStation if !sony.is_empty() => sony.into(),
        Rim::Xbox if !xbox.is_empty() => xbox.into(),
        _ => format!("Button {button}"),
    }
}

fn wheel_axis(rim: Rim, axis: u8, up: bool) -> String {
    let known = rim != Rim::Other;
    let name = match axis {
        0 => "Wheel".into(),
        1 if known => "Gas pedal".into(),
        2 if known => "Brake pedal".into(),
        3 if known => "Clutch".into(),
        _ => format!("Axis {axis}"),
    };
    // Pedals go down, and turning right goes up.
    if up == (axis == 0) { name } else { format!("{name}, reversed") }
}

/// Everything it takes to name a button.
#[derive(Clone, Copy)]
pub struct Names<'a> {
    pub labels: &'a Labels,
    pub settings: &'a Settings,
    pub style: Style,
    pub rim: Rim,
    /// What the player last used.
    pub device: Device,
}

impl<'a> Names<'a> {
    pub fn new(controls: &Controls, settings: &'a Settings, labels: &'a Labels) -> Self {
        Self {
            labels,
            settings,
            style: controls.pad.style,
            rim: controls.wheel.rim,
            device: controls.device,
        }
    }

    pub fn press(self, device: Device, press: Press) -> String {
        match press {
            Press::Key(k) => self.labels.key(k),
            Press::Button(b) if b >= pad::FIRST => pad_button(self.style, b),
            Press::Button(b) => wheel_button(self.rim, b),
            Press::Axis(a, up) if device == Device::Gamepad => pad_axis(self.style, a, up).into(),
            Press::Axis(a, up) => wheel_axis(self.rim, a, up),
        }
    }

    /// Everything that does this on a device, or nothing.
    pub fn all(self, device: Device, action: Action) -> Option<String> {
        let s = self.settings;
        let mine = |p: &Press| s.binds.counts(device, s.behind(device, action), *p, s.manual);
        let names: Vec<_> = s.bound(device, action).into_iter().flatten().filter(mine).map(|p| self.press(device, p)).collect();
        if let ["Left Shift" | "Left Ctrl", "Right Shift" | "Right Ctrl"] = names.iter().map(|n| &**n).collect::<Vec<_>>()[..] {
            return Some(names[0].trim_start_matches("Left ").into());
        }
        (!names.is_empty()).then(|| names.join(" or "))
    }

    /// The first of them, on what the player holds.
    pub fn one(self, action: Action) -> Option<String> {
        let s = self.settings;
        let mine = |p: &Press| s.binds.counts(self.device, s.behind(self.device, action), *p, s.manual);
        let first = s.bound(self.device, action).into_iter().flatten().find(mine);
        first.map(|p| self.press(self.device, p))
    }

    /// The same for a hint, which has to say something.
    pub fn hint(self, action: Action) -> String {
        self.one(action).unwrap_or_else(|| "(no button, see Settings)".into())
    }

    /// Chooses in menus and goes on after a round. It never changes.
    pub fn confirm(self) -> String {
        match self.device {
            Device::Keyboard => "Enter".into(),
            Device::Gamepad => face(self.style, 0).into(),
            Device::Wheel => wheel_button(self.rim, 0),
        }
    }

    /// Back, in the menus.
    pub fn back(self) -> String {
        match self.device {
            Device::Keyboard => "Esc".into(),
            Device::Gamepad => face(self.style, 1).into(),
            Device::Wheel => wheel_button(self.rim, 2),
        }
    }

    /// Opens the menu.
    pub fn menu(self) -> String {
        match self.device {
            Device::Keyboard => "Esc".into(),
            Device::Gamepad => pad_button(self.style, pad::MENU),
            Device::Wheel => wheel_button(self.rim, super::OPTIONS_BUTTON),
        }
    }
}

#[cfg(windows)]
mod layout {
    use bevy::input::keyboard::KeyCode::{self, *};

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MapVirtualKeyW(code: u32, kind: u32) -> u32;
    }

    /// The rows of a keyboard, in the order of their numbers in the hardware.
    const ROWS: [(u32, &[KeyCode]); 5] = [
        (0x02, &[Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0, Minus, Equal]),
        (0x10, &[KeyQ, KeyW, KeyE, KeyR, KeyT, KeyY, KeyU, KeyI, KeyO, KeyP, BracketLeft, BracketRight]),
        (0x1E, &[KeyA, KeyS, KeyD, KeyF, KeyG, KeyH, KeyJ, KeyK, KeyL, Semicolon, Quote, Backquote]),
        (0x2B, &[Backslash, KeyZ, KeyX, KeyC, KeyV, KeyB, KeyN, KeyM, Comma, Period, Slash]),
        (0x56, &[IntlBackslash]),
    ];

    /// What the key gives without Shift, in the layout that is on.
    pub fn printed(key: KeyCode) -> Option<char> {
        let code = ROWS.iter().find_map(|(first, row)| Some(first + row.iter().position(|k| *k == key)? as u32))?;
        const TO_KEY: u32 = 1;
        const TO_CHAR: u32 = 2;
        // SAFETY: only numbers go in and out.
        let c = unsafe { MapVirtualKeyW(MapVirtualKeyW(code, TO_KEY), TO_CHAR) };
        // The highest bit marks accents that wait for a letter.
        char::from_u32(c & 0xFFFF).filter(|c| !c.is_control() && !c.is_whitespace()).and_then(|c| c.to_uppercase().next())
    }
}

#[cfg(not(windows))]
mod layout {
    pub fn printed(_: bevy::input::keyboard::KeyCode) -> Option<char> {
        None
    }
}
