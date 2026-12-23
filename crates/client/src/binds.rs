//! Which key, button or axis does what. Every player can change it, for each kind of device.
//!
//! Finding the way in the menus isn't here: that never changes, so nobody can lock themselves out.

mod names;

use std::fmt::Write;

use bevy::input::keyboard::KeyCode;

use crate::{
    input::{Device, pad},
    settings::Settings,
};
pub use names::{Labels, Names};

/// Something to do. `ALL` has them in the order of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Gas,
    Brake,
    Left,
    Right,
    Handbrake,
    Boost,
    Lob,
    GearDown,
    GearUp,
    Camera,
    LookLeft,
    LookRight,
    LookBack,
    Horn,
    Siren,
    Door,
    Run,
    Jump,
    Fix,
    Chat,
    Talk,
    Phrase(u8),
    Again,
    NewTraffic,
    Traffic,
    Mode,
    Course,
    Car,
    Bot,
    NewBall,
    Help,
    Softer,
    Stronger,
    SwapPedals,
    /// Also works in the menus.
    Picture,
    /// The scorecard of mini golf, for as long as it is held.
    Card,
    /// The wheel of emotes, for as long as it is held. A tap does the last one again.
    Emote,
}
use Action::*;

/// Where an action works. Two that are never there at the same time can share a key.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Place {
    driving: bool,
    walking: bool,
    online: bool,
    alone: bool,
}

/// Headings on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Driving,
    Walking,
    Others,
    Alone,
    Rest,
}

impl Action {
    pub const ALL: [Action; 42] = [
        Gas, Brake, Left, Right, Handbrake, Boost, Lob, GearDown, GearUp, Camera, LookLeft, LookRight, LookBack, Horn, Siren,
        Door, Run, Jump, Fix, Chat, Talk, Phrase(0), Phrase(1), Phrase(2), Phrase(3), Phrase(4), Phrase(5), Again, NewTraffic,
        Traffic, Mode, Course, Car, Bot, NewBall, Help, Softer, Stronger, SwapPedals,
        Picture, Card, Emote,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|a| *a == self).expect("every action is in the list")
    }

    pub fn group(self) -> Group {
        match self {
            Gas | Brake | Left | Right | Handbrake | Boost | Lob | GearDown | GearUp | Camera | LookLeft | LookRight
            | LookBack | Horn | Siren => Group::Driving,
            Door | Run | Jump | Fix => Group::Walking,
            Chat | Talk | Phrase(_) => Group::Others,
            Again | NewTraffic | Traffic | Mode | Course | Car | Bot | NewBall => Group::Alone,
            Help | Softer | Stronger | SwapPedals | Picture | Card | Emote => Group::Rest,
        }
    }

    pub fn name(self, device: Device) -> &'static str {
        match self {
            Gas => "Gas",
            Brake => "Brake",
            Left => "Steer left",
            Right if device == Device::Wheel => "Steer",
            Right => "Steer right",
            Handbrake => "Handbrake",
            Boost => "Boost",
            Lob => "Lob",
            GearDown => "Gear down, reverse",
            GearUp => "Gear up",
            Camera => "Camera",
            LookLeft => "Look left",
            LookRight => "Look right",
            LookBack => "Look back",
            Horn => "Horn",
            Siren => "Police siren",
            Door => "Get out, in or steal",
            Run => "Run",
            Jump => "Jump",
            Fix => "Repair",
            Chat => "Chat",
            Talk => "Talk (voice chat)",
            Phrase(i) => ["Quick phrase 1", "Quick phrase 2", "Quick phrase 3", "Quick phrase 4", "Quick phrase 5", "Quick phrase 6"]
                [usize::from(i).min(5)],
            Again => "Start again",
            NewTraffic => "New traffic",
            Traffic => "Amount of traffic",
            Mode => "Golf or race",
            Course => "Next course",
            Car => "Next car",
            Bot => "The bot drives",
            NewBall => "Ball back (no traffic)",
            Help => "Show the controls",
            Softer => "Wheel strength down",
            Stronger => "Wheel strength up",
            SwapPedals => "Swap the pedals",
            Picture => "Save a picture",
            Card => "Scorecard (hold)",
            Emote => "Emotes (hold)",
        }
    }

    /// In the settings file. Never change these.
    fn key(self) -> &'static str {
        match self {
            Gas => "gas",
            Brake => "brake",
            Left => "left",
            Right => "right",
            Handbrake => "handbrake",
            Boost => "boost",
            Lob => "lob",
            GearDown => "gear_down",
            GearUp => "gear_up",
            Camera => "camera",
            LookLeft => "look_left",
            LookRight => "look_right",
            LookBack => "look_back",
            Horn => "horn",
            Siren => "siren",
            Door => "door",
            Run => "run",
            Jump => "jump",
            Fix => "fix",
            Chat => "chat",
            Talk => "talk",
            Phrase(i) => ["phrase_1", "phrase_2", "phrase_3", "phrase_4", "phrase_5", "phrase_6"][usize::from(i).min(5)],
            Again => "again",
            NewTraffic => "new_traffic",
            Traffic => "traffic",
            Mode => "mode",
            Course => "course",
            Car => "car",
            Bot => "bot",
            NewBall => "new_ball",
            Help => "help",
            Softer => "softer",
            Stronger => "stronger",
            SwapPedals => "swap_pedals",
            Picture => "picture",
            Card => "card",
            Emote => "emote",
        }
    }

    /// Whether this device can do it.
    pub fn is_on(self, device: Device) -> bool {
        match device {
            Device::Keyboard => true,
            _ if matches!(self, Picture | Card | Emote) => true,
            // Without letters there is nothing to chat with.
            _ if matches!(self.group(), Group::Alone | Group::Rest) || self == Chat => false,
            Device::Gamepad => true,
            // One axis does both ways.
            Device::Wheel => self != Left,
        }
    }

    fn place(self) -> Place {
        let everywhere = Place { driving: true, walking: true, online: true, alone: true };
        match self {
            // These walk as well.
            Gas | Brake | Left | Right | LookLeft | LookRight | LookBack | Door | Camera => everywhere,
            Handbrake | Boost | Lob | GearDown | GearUp | Horn | Siren => Place { walking: false, ..everywhere },
            Run | Jump | Fix => Place { driving: false, ..everywhere },
            Chat | Talk | Phrase(_) => Place { alone: false, ..everywhere },
            Again | NewTraffic | Traffic | Mode | Course | Car | Bot | NewBall => Place { online: false, ..everywhere },
            Help | Softer | Stronger | SwapPedals | Picture | Card | Emote => everywhere,
        }
    }

    fn is_gear(self) -> bool {
        matches!(self, GearDown | GearUp)
    }

    /// Whether both can be wanted at the same moment, so that they need keys of their own.
    fn clashes(self, other: Action) -> bool {
        let (a, b) = (self.place(), other.place());
        // The paddles are gears with a manual gearbox, and otherwise boost and lob.
        // The wheel of emotes leaves it to the stick to open it if somebody talks with its button.
        let shared = |one: Action, rest: Action| one.is_gear() && matches!(rest, Boost | Lob) || (one, rest) == (Emote, Talk);
        self != other
            && (a.driving && b.driving || a.walking && b.walking)
            && (a.online && b.online || a.alone && b.alone)
            && !shared(self, other)
            && !shared(other, self)
    }

    fn usual(self, device: Device) -> Slots {
        use KeyCode::*;
        let key = |k| Some(Press::Key(k));
        let button = |b| Some(Press::Button(b));
        let axis = |a, up| Some(Press::Axis(a, up));
        let none = [None, None];
        match device {
            Device::Keyboard => match self {
                Gas => [key(KeyW), key(ArrowUp)],
                Brake => [key(KeyS), key(ArrowDown)],
                Left => [key(KeyA), key(ArrowLeft)],
                Right => [key(KeyD), key(ArrowRight)],
                Handbrake | Jump => [key(Space), None],
                Boost | Run => [key(ShiftLeft), key(ShiftRight)],
                Lob => [key(ControlLeft), key(ControlRight)],
                GearDown => [key(KeyQ), None],
                GearUp | Fix => [key(KeyE), None],
                Camera => [key(Tab), None],
                LookLeft | LookRight => none,
                LookBack => [key(KeyZ), None],
                Horn => [key(KeyF), None],
                Siren => [key(KeyG), None],
                Door => [key(KeyC), None],
                Chat | Traffic => [key(KeyT), None],
                Talk | Course => [key(KeyV), None],
                Phrase(i) => [key([Digit1, Digit2, Digit3, Digit4, Digit5, Digit6][usize::from(i).min(5)]), None],
                Action::Again => [key(KeyR), None],
                NewTraffic => [key(KeyN), None],
                Mode => [key(KeyM), None],
                Car => [key(KeyX), None],
                Bot => [key(KeyB), None],
                NewBall => [key(KeyY), None],
                Action::Help => [key(KeyH), None],
                Softer => [key(BracketLeft), None],
                Stronger => [key(BracketRight), None],
                SwapPedals => [key(KeyP), None],
                Picture => [key(F12), None],
                Card => [key(KeyL), None],
                Emote => [key(Backquote), key(KeyJ)],
            },
            Device::Gamepad => match self {
                Gas => [axis(5, true), None],
                Brake => [axis(4, true), None],
                Left => [axis(0, false), None],
                Right => [axis(0, true), None],
                Handbrake | Jump => [button(pad::A), None],
                // Fingers that have nothing else to do while the thumbs steer and pull the handbrake.
                Boost => [button(pad::RB), None],
                Lob => [button(pad::LB), None],
                GearUp | Run => [button(pad::B), None],
                GearDown | Fix => [button(pad::X), None],
                Camera => [button(pad::Y), None],
                Horn => [button(pad::LEFT_STICK), None],
                Siren => [button(pad::UP), None],
                Door => [button(pad::DOWN), None],
                Talk => [button(pad::RIGHT_STICK), None],
                Phrase(0) => [button(pad::LEFT), None],
                Phrase(1) => [button(pad::RIGHT), None],
                Card => [button(pad::BACK), None],
                // The thumb that has it steers nothing, and chooses with the same stick.
                Emote => [button(pad::RIGHT_STICK), None],
                _ => none,
            },
            // As a G29 has them. A G920 has all of these too, see `wheel::Rim`.
            Device::Wheel => match self {
                Gas => [axis(1, false), None],
                Brake => [axis(2, false), None],
                Right => [axis(0, true), None],
                Handbrake => [button(1), axis(3, false)],
                Jump => [button(1), None],
                Boost | Run => [button(6), button(4)],
                Lob => [button(7), button(5)],
                GearDown => [button(5), None],
                GearUp => [button(4), None],
                Camera => [button(2), None],
                LookLeft => [button(wheel::D_PAD + 3), None],
                LookRight => [button(wheel::D_PAD + 1), None],
                LookBack => [button(wheel::D_PAD + 2), None],
                Horn | Fix => [button(0), None],
                Siren => [button(3), None],
                Door => [button(wheel::D_PAD), None],
                Talk => [button(10), button(11)],
                Card => [button(8), None],
                // Plus, next to the thumb.
                Emote => [button(19), None],
                _ => none,
            },
        }
    }
}

/// One thing to press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Key(KeyCode),
    /// A button of a gamepad (from `pad::FIRST` on) or of a wheel.
    Button(usize),
    /// An axis by its number, and whether it goes up when pressed. The pedals of a wheel go down.
    /// On a gamepad: left stick, right stick, triggers.
    Axis(u8, bool),
}

/// The only wheel button that opens the menu while driving. On a gamepad it is Menu.
pub const OPTIONS_BUTTON: usize = 9;

impl Press {
    /// Whether an action on this device can have it. What leads to the menu can't be taken.
    pub fn fits(self, device: Device, action: Action) -> bool {
        match (device, self) {
            // With Ctrl or Alt held, letters are shortcuts and not meant for the chat.
            (Device::Keyboard, Press::Key(k)) => {
                let shortcut = [KeyCode::ControlLeft, KeyCode::ControlRight, KeyCode::AltLeft, KeyCode::AltRight].contains(&k);
                names::KEYS.contains(&k) && !(shortcut && action == Chat)
            }
            (Device::Gamepad, Press::Button(b)) => (pad::FIRST..pad::STICK_UP).contains(&b) && !matches!(b, pad::MENU | pad::GUIDE),
            (Device::Gamepad, Press::Axis(a, up)) => a < 4 || a < 6 && up,
            // A wheel is not a button.
            (Device::Wheel, Press::Button(b)) => b < pad::FIRST && b != OPTIONS_BUTTON && action != Right,
            (Device::Wheel, Press::Axis(a, _)) => a < AXES as u8,
            _ => false,
        }
    }

    fn to_text(self) -> String {
        match self {
            Press::Key(k) => format!("{k:?}"),
            Press::Button(b) => format!("button{b}"),
            Press::Axis(a, up) => format!("axis{a}{}", if up { "up" } else { "down" }),
        }
    }

    fn from_text(text: &str) -> Option<Self> {
        if let Some(b) = text.strip_prefix("button") {
            return b.parse().ok().map(Press::Button);
        }
        if let Some(a) = text.strip_prefix("axis") {
            let up = a.strip_suffix("up");
            return up.or(a.strip_suffix("down"))?.parse().ok().map(|a| Press::Axis(a, up.is_some()));
        }
        names::KEYS.into_iter().find(|k| format!("{k:?}") == text).map(Press::Key)
    }
}

/// Axes of a wheel that are looked at.
pub const AXES: usize = 8;

/// Up to two for each action.
pub type Slots = [Option<Press>; 2];

/// What happened to the others when an action got a new key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub action: Action,
    /// What it got in exchange, if anything.
    pub now: Option<Press>,
}

pub const DEVICES: [Device; 3] = [Device::Keyboard, Device::Gamepad, Device::Wheel];

#[derive(Clone, Debug, PartialEq)]
pub struct Binds([[Slots; Action::ALL.len()]; 3]);

impl Default for Binds {
    fn default() -> Self {
        Self(DEVICES.map(|d| Action::ALL.map(|a| a.usual(d))))
    }
}

impl Binds {
    pub fn get(&self, device: Device, action: Action) -> Slots {
        self.0[device as usize][action.index()]
    }

    fn slots(&mut self, device: Device, action: Action) -> &mut Slots {
        &mut self.0[device as usize][action.index()]
    }

    pub fn is_usual(&self, device: Device, action: Action) -> bool {
        self.get(device, action) == action.usual(device)
    }

    pub fn reset_all(&mut self, device: Device) {
        self.0[device as usize] = Action::ALL.map(|a| a.usual(device));
    }

    /// Whoever else uses this and can't at the same time.
    fn rivals(&self, device: Device, action: Action, press: Press) -> impl Iterator<Item = (Action, usize)> {
        let all = Action::ALL.into_iter().filter(move |a| a.clashes(action));
        all.flat_map(move |a| (0..2).map(move |i| (a, i))).filter(move |(a, i)| self.get(device, *a)[*i] == Some(press))
    }

    /// Gives an action a new key. The one it had goes to whoever used the new one, if they can
    /// have it. The same key again takes it away.
    pub fn put(&mut self, device: Device, action: Action, slot: usize, press: Press) -> Vec<Moved> {
        let had = self.get(device, action);
        if had[slot] == Some(press) {
            self.slots(device, action)[slot] = None;
            return vec![];
        }
        let mut old = had[slot];
        self.slots(device, action)[slot] = Some(press);
        if had[1 - slot] == Some(press) {
            // It only changes places.
            self.slots(device, action)[1 - slot] = old;
            return vec![];
        }
        let rivals: Vec<_> = self.rivals(device, action, press).collect();
        let mut moved = Vec::new();
        for (other, i) in rivals {
            self.slots(device, other)[i] = None;
            let free = |p: &Press| p.fits(device, other) && self.rivals(device, other, *p).next().is_none();
            let now = old.filter(free);
            if now.is_some() {
                self.slots(device, other)[i] = now;
                old = None;
            }
            moved.push(Moved { action: other, now });
        }
        moved
    }

    /// Back to what it was at first. Whoever has that key now loses it.
    pub fn reset(&mut self, device: Device, action: Action) -> Vec<Moved> {
        let usual = action.usual(device);
        *self.slots(device, action) = usual;
        let rivals: Vec<_> = usual.into_iter().flatten().flat_map(|p| self.rivals(device, action, p).collect::<Vec<_>>()).collect();
        rivals.iter().for_each(|(other, i)| self.slots(device, *other)[*i] = None);
        rivals.into_iter().map(|(action, _)| Moved { action, now: None }).collect()
    }

    /// Whether this press means this action now. Gears share theirs with boost and lob: they
    /// have it with a manual gearbox, and only then.
    pub fn counts(&self, device: Device, action: Action, press: Press, manual: bool) -> bool {
        let has = |a: Action| self.get(device, a).contains(&Some(press));
        match action {
            Boost | Lob if manual => !has(GearDown) && !has(GearUp),
            GearDown | GearUp if !manual => !has(Boost) && !has(Lob),
            _ => true,
        }
    }

    /// Only what differs from the usual, so that a later version can still change that.
    pub fn to_text(&self, device: Device) -> String {
        let mut text = String::new();
        for a in Action::ALL.into_iter().filter(|a| !self.is_usual(device, *a)) {
            let slots = self.get(device, a).map(|p| p.map_or("none".into(), Press::to_text));
            let _ = write!(text, "{}={} ", a.key(), slots.join("+"));
        }
        text.trim_end().into()
    }

    /// Whatever can't be read, or can't be, keeps its usual keys.
    pub fn read(&mut self, device: Device, text: &str) {
        self.reset_all(device);
        let mut changed = Vec::new();
        for entry in text.split_whitespace() {
            let Some((key, value)) = entry.split_once('=') else { continue };
            let Some(action) = Action::ALL.into_iter().find(|a| a.key() == key && a.is_on(device)) else { continue };
            let read = |t: &str| match t {
                "none" => Some(None),
                _ => Press::from_text(t).filter(|p| p.fits(device, action)).map(Some),
            };
            if let Some((a, b)) = value.split_once('+')
                && let (Some(a), Some(b)) = (read(a), read(b))
            {
                *self.slots(device, action) = [a, b];
                changed.push(action);
            }
        }
        // The usual key of something new in this version may be taken already. What the player chose stays.
        for a in Action::ALL.into_iter().filter(|a| !changed.contains(a)) {
            let taken = |p: &Press| self.rivals(device, a, *p).any(|(other, _)| changed.contains(&other));
            let left = self.get(device, a).map(|p| p.filter(|p| !taken(p)));
            *self.slots(device, a) = left;
        }
    }
}

impl Settings {
    /// With the pedals swapped, gas does what the brake is set to, and the other way round.
    pub fn behind(&self, device: Device, action: Action) -> Action {
        match action {
            Gas if self.swap_pedals && device == Device::Wheel => Brake,
            Brake if self.swap_pedals && device == Device::Wheel => Gas,
            _ => action,
        }
    }

    pub fn bound(&self, device: Device, action: Action) -> Slots {
        self.binds.get(device, self.behind(device, action))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chosen_keys_are_kept_and_damage_costs_only_itself() {
        for device in DEVICES {
            let mut binds = Binds::default();
            assert_eq!(binds.to_text(device), "");
            binds.put(device, Horn, 1, binds.get(device, Gas)[0].unwrap());
            binds.put(device, Boost, 0, binds.get(device, Boost)[0].unwrap());
            let mut read = Binds::default();
            read.read(device, &binds.to_text(device));
            assert_eq!(read, binds);
        }
        let mut read = Binds::default();
        // Nonsense, a key that belongs to the menus, an unknown action, half an entry, and a good one.
        read.read(Device::Keyboard, "gas=KeyZZ+none brake=Escape+none fly=KeyL+none left=KeyL = horn=KeyK+none");
        let mut good = Binds::default();
        good.put(Device::Keyboard, Horn, 0, Press::Key(KeyCode::KeyK));
        assert_eq!(read, good);
        // The menu buttons of the others are out of reach as well.
        read.read(Device::Gamepad, "horn=button206+none");
        read.read(Device::Wheel, "horn=button9+none right=button3+none gas=axis99up+none");
        assert_eq!(read, good);
    }

    #[test]
    fn nothing_does_two_things_at_once() {
        let clean = |b: &Binds, device: Device| {
            Action::ALL.into_iter().all(|a| b.get(device, a).into_iter().flatten().all(|p| b.rivals(device, a, p).next().is_none()))
        };
        for device in DEVICES {
            let mut binds = Binds::default();
            assert!(clean(&binds, device), "{device:?} as it comes");
            for a in Action::ALL.into_iter().filter(|a| a.is_on(device)) {
                for b in Action::ALL.into_iter().filter(|b| b.is_on(device)) {
                    let Some(press) = binds.get(device, b)[0].filter(|p| p.fits(device, a)) else { continue };
                    binds.put(device, a, 0, press);
                    assert!(clean(&binds, device), "{device:?}: {a:?} takes the key of {b:?}");
                }
                binds.reset(device, a);
                assert!(clean(&binds, device) && binds.is_usual(device, a));
            }
        }
        // A swap, as the page promises.
        let mut binds = Binds::default();
        let moved = binds.put(Device::Keyboard, Horn, 0, Press::Key(KeyCode::KeyQ));
        assert_eq!(moved, [Moved { action: GearDown, now: Some(Press::Key(KeyCode::KeyF)) }]);
    }
}
