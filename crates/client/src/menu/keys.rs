//! The page where every button can be changed, and what listens for the new one.

use bevy::{input::keyboard::KeyboardInput, prelude::*};

use super::{
    Ctx, Id, Move, Page, Tab,
    pages::View,
    ui::{El, Rows, Spot, bold, line, medium, space},
    wheel_move,
};
use crate::{
    audio::UiSound,
    binds::{Action, DEVICES, Group, Moved, Names, OPTIONS_BUTTON, Press},
    hud::{ACCENT, CREAM, DIM, EMPTY},
    input::{Controls, Device, pad, pad_axis},
    prompts::{Look, key, mark},
};

/// Seconds to press something. After that everything stays as it was, so nobody gets stuck
/// here without the device in question.
const PATIENCE: f32 = 10.0;

/// An action waits for its new button.
#[derive(Clone, Debug)]
pub struct Ask {
    device: Device,
    action: Action,
    slot: usize,
    left: f32,
    /// Where the axes were when it began.
    rest: Option<Vec<f32>>,
}

/// Six for the gamepad, then those of the wheel.
fn axes(controls: &Controls) -> Vec<f32> {
    let pad = (0..6).map(|a| pad_axis(&controls.pad, a, true) - pad_axis(&controls.pad, a, false));
    pad.chain(controls.wheel.axes.iter().copied()).collect()
}

pub fn ask(ctx: &mut Ctx, action: Action, slot: u8) {
    let device = ctx.menu.device;
    ctx.menu.ask = Some(Ask { device, action, slot: slot.into(), left: PATIENCE, rest: None });
    ctx.menu.news.clear();
}

/// Takes what is pressed for the action that waits, instead of the menu. Returns false if none does.
pub fn listen(ctx: &mut Ctx, keys: &[KeyboardInput], pressed: &[usize], clicked: bool, dt: f32) -> bool {
    let Some(mut ask) = ctx.menu.ask.take() else { return false };
    if ctx.page() != Some(Page::Settings) || ctx.menu.tab != Tab::Buttons {
        return false;
    }
    let (device, action) = (ask.device, ask.action);
    ask.left -= dt;
    let own = |b: usize| (b >= pad::FIRST) == (device == Device::Gamepad) && device != Device::Keyboard;
    let menu = |b: &usize| matches!(*b, pad::MENU | OPTIONS_BUTTON) || !own(*b) && wheel_move(*b) == Some(Move::Back);
    if ask.left <= 0.0 || clicked || keys.iter().any(|k| k.key_code == KeyCode::Escape) || pressed.iter().any(menu) {
        ctx.menu.news = "Nothing changed.".into();
        ctx.sounds.write(UiSound::Back);
        return true;
    }
    let now = axes(&ctx.controls);
    // Something was plugged in or out.
    let rest = ask.rest.take().filter(|r| r.len() == now.len()).unwrap_or_else(|| now.clone());
    let behind = ctx.settings.behind(device, action);
    // Nobody wants to steer with the brake because they leaned on the wheel.
    let steers = ctx.settings.bound(Device::Wheel, Action::Right);
    let moved = |axis: usize| {
        let (at, first, enough) = match device {
            Device::Gamepad if axis < 6 => (axis, 0, 0.6),
            // Half of its way.
            Device::Wheel if action == Action::Right => (axis + 6, 6, 0.3),
            Device::Wheel => (axis + 6, 6, 1.0),
            _ => return None,
        };
        let by = now.get(at)? - rest[at];
        let press = Press::Axis((at - first) as u8, by > 0.0);
        let steering = matches!(press, Press::Axis(a, _) if steers.iter().flatten().any(|s| matches!(s, Press::Axis(b, _) if a == *b)));
        let other = device == Device::Wheel && action != Action::Right && steering;
        (by.abs() > enough && !other).then_some(press)
    };
    let press = match device {
        Device::Keyboard => keys.iter().find(|k| !k.repeat).map(|k| Press::Key(k.key_code)),
        _ => pressed.iter().find(|b| own(**b)).map(|b| Press::Button(*b)).filter(|p| p.fits(device, behind)).or_else(|| (0..8).find_map(moved)),
    };
    let Some(press) = press else {
        ask.rest = Some(rest);
        ctx.menu.ask = Some(ask);
        return true;
    };
    if !press.fits(device, behind) {
        ctx.menu.news = "That key can't be used here. Try another one.".into();
        ask.rest = Some(rest);
        ctx.menu.ask = Some(ask);
        return true;
    }
    let moved = ctx.settings.binds.put(device, behind, ask.slot, press);
    let name = called(ctx, device, press);
    let what = action.name(device);
    let has = ctx.settings.bound(device, action).contains(&Some(press));
    ctx.menu.news = if !has {
        format!("{what} no longer has {name}.")
    } else if moved.is_empty() {
        format!("{what} is on {name} now.")
    } else {
        format!("{what} is on {name} now. {}", lost(ctx, device, &moved))
    };
    ctx.sounds.write(UiSound::Confirm);
    true
}

fn called(ctx: &Ctx, device: Device, press: Press) -> String {
    Names::new(&ctx.controls, &ctx.settings, &ctx.labels).press(device, press)
}

/// What the others got instead.
fn lost(ctx: &Ctx, device: Device, moved: &[Moved]) -> String {
    let say = |m: &Moved| {
        let what = ctx.settings.behind(device, m.action).name(device);
        match m.now {
            Some(p) => format!("{what} had it, and got {} for it.", called(ctx, device, p)),
            None => format!("{what} had it, and lost it."),
        }
    };
    moved.iter().map(say).collect::<Vec<_>>().join(" ")
}

pub fn reset(ctx: &mut Ctx, action: Action) {
    let device = ctx.menu.device;
    let behind = ctx.settings.behind(device, action);
    let moved = ctx.settings.binds.reset(device, behind);
    ctx.menu.news = format!("{} is as it was at first. {}", action.name(device), lost(ctx, device, &moved));
}

/// The second time does it.
pub fn reset_all(ctx: &mut Ctx) {
    if ctx.menu.sure != Some(Id::ResetBinds) {
        ctx.menu.sure = Some(Id::ResetBinds);
        return;
    }
    ctx.menu.sure = None;
    let device = ctx.menu.device;
    ctx.settings.binds.reset_all(device);
    if device == Device::Wheel {
        ctx.settings.swap_pedals = false;
    }
    ctx.menu.news = format!("{} is as it was at first.", name(device));
}

pub fn step(device: Device, by: i32) -> Device {
    DEVICES[(device as i32 + by).rem_euclid(3) as usize]
}

fn name(device: Device) -> &'static str {
    match device {
        Device::Keyboard => "Keyboard",
        Device::Gamepad => "Gamepad",
        Device::Wheel => "Steering wheel",
    }
}

pub fn page(v: &View, rows: Rows) -> Vec<El> {
    let device = v.menu.device;
    let names = v.names;
    let groups: &[&[Group]] = match device {
        Device::Keyboard => &[&[Group::Driving], &[Group::Riding, Group::Walking, Group::Others], &[Group::Alone, Group::Rest]],
        _ => &[&[Group::Driving], &[Group::Walking, Group::Others, Group::Rest]],
    };
    let (label, cell, again) = if device == Device::Keyboard { (185.0, 112.0, 46.0) } else { (230.0, 185.0, 60.0) };
    let columns = groups.iter().map(|groups| {
        let mut column = El::new(Node { flex_direction: FlexDirection::Column, ..default() });
        for (i, group) in groups.iter().enumerate() {
            if i > 0 {
                column = column.kids([space(4.0)]);
            }
            let title = match group {
                Group::Driving => "In the car",
                Group::Riding => "On a bike",
                Group::Walking => "On foot",
                Group::Others => "With others",
                Group::Alone => "Playing alone",
                Group::Rest => "Always",
            };
            column = column.kids([medium(title, 19.0, ACCENT)]);
            let own = Action::ALL.into_iter().filter(|a| a.group() == *group && a.is_on(device));
            column = column.kids(own.map(|a| row(v, rows, names, a, [label, cell, again])));
        }
        column
    });
    let mut all = line(24.0).kids(columns).inset();
    all.node.align_items = AlignItems::FlexStart;
    all.node.min_height = px(445);
    let here = match device {
        Device::Keyboard => true,
        Device::Gamepad => v.pad.is_some(),
        Device::Wheel => v.wheel.device.is_some(),
    };
    let what = match device {
        Device::Keyboard => "key",
        Device::Gamepad => "button, trigger or stick",
        Device::Wheel => "button, paddle or pedal",
    };
    let (news, color) = if let Some(ask) = &v.menu.ask {
        let has = v.settings.bound(device, ask.action)[ask.slot];
        let how = match (device, ask.action) {
            (Device::Wheel, Action::Right) => "Turn the wheel to the right".into(),
            (_, a) => format!("Press the new {what} for: {}", a.name(device)),
        };
        let away = has.map_or(String::new(), |p| format!("   {} again takes it away.", names.marked(device, p)));
        (format!("{}{how}.{away}   {} leaves it as it is.", if v.menu.news.is_empty() { String::new() } else { format!("{}  ", v.menu.news) }, key("Esc")), ACCENT)
    } else if !v.menu.news.is_empty() {
        (v.menu.news.clone(), CREAM)
    } else {
        let shift = |p: &Press| matches!(p, Press::Key(KeyCode::ShiftLeft | KeyCode::ShiftRight));
        let look = match device {
            Device::Keyboard if cfg!(windows) && v.settings.bound(device, Action::Boost).iter().flatten().any(shift) => {
                "If five quick boosts make Windows ask about Sticky Keys, say no there, or give Boost another key."
            }
            Device::Keyboard => &format!("{} Look around. {} always opens the chat too.", mark(Look::RightMouse, "Right mouse button"), key("Enter")),
            Device::Gamepad => "The stick that doesn't steer looks around, or moves you on a bike.",
            Device::Wheel if v.settings.manual => "Paddles always shift.",
            Device::Wheel => "Paddles always shift. The automatic gearbox takes over again after five seconds.",
        };
        let missing = if here { "" } else { "None is plugged in right now. " };
        (format!("{missing}{look} The keys for the menus never change."), DIM)
    };
    let sure = v.menu.sure == Some(Id::ResetBinds);
    vec![
        rows.wide_stepper(Id::BindDevice, "What to change", 260.0, [bold(name(device), 27.0, rows.ink(Id::BindDevice, CREAM))]),
        all,
        medium(news, 20.0, color).inset(),
        rows.button(Id::ResetBinds, if sure { "Really all of them? Choose again" } else { "Reset all of these" }, 26.0),
    ]
}

fn row(v: &View, rows: Rows, names: Names, action: Action, [label, cell, again]: [f32; 3]) -> El {
    let device = v.menu.device;
    let node = |width: f32| Node {
        width: px(width),
        height: px(23),
        padding: UiRect::axes(px(7), px(0)),
        align_items: AlignItems::Center,
        overflow: Overflow::clip(),
        ..default()
    };
    let mut kids = vec![El::new(Node { padding: UiRect::ZERO, ..node(label) }).kids([medium(action.name(device), 18.0, CREAM)])];
    for (i, press) in v.settings.bound(device, action).into_iter().enumerate() {
        let id = Id::Bind(action, i as u8);
        let waits = v.menu.ask.as_ref().is_some_and(|a| a.action == action && a.slot == i);
        let text = match press {
            _ if waits => "...".into(),
            // Pedals have names too long to be drawn as buttons here.
            Some(p @ Press::Axis(..)) if device == Device::Wheel => names.press(device, p),
            Some(p) => names.marked(device, p),
            None => "-".into(),
        };
        let ink = if press.is_some() || waits { CREAM } else { DIM };
        let fill = if rows.focused(id) { ACCENT } else { EMPTY };
        kids.push(El::new(node(cell)).fill(fill).spot(Spot::Item(id)).kids([medium(text, 17.0, rows.ink(id, ink))]));
    }
    if !v.settings.binds.is_usual(device, v.settings.behind(device, action)) {
        let id = Id::ResetBind(action);
        let fill = if rows.focused(id) { ACCENT } else { Color::NONE };
        kids.push(El::new(node(again)).fill(fill).spot(Spot::Item(id)).kids([medium("reset", 15.0, rows.ink(id, ACCENT))]));
    } else {
        kids.push(El::new(node(again)));
    }
    let mut row = line(4.0).kids(kids);
    row.node.height = px(25);
    row
}
