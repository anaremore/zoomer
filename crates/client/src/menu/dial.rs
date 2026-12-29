//! The wheel to mix a color on, in place of the list it was opened from. Whatever wears the color shows it at once.
//!
//! A mock: it can be looked at with `--menu-shots DIR --menu-part wheel`, and nothing in the game leads there yet.

use bevy::prelude::*;

use super::{
    Id, Menu,
    pages::{View, heading, portrait, print},
    ui::{El, INK, Rows, bold, column, line, medium, panel, space, spring},
};
use crate::{
    art::Rgb,
    finale::thousands,
    hud::{ACCENT, CREAM, DIM, EMPTY},
    mixer::{Mix, is_light},
    people::Slot,
    prompts::key,
};

/// What all plain paints of the shop cost together. Whatever somebody paid for one of them comes off.
pub const PRICE: u32 = 5_750;

/// What gets the color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Of {
    Car,
    /// The first or second color of what a driver wears.
    Cloth(Slot, usize),
}

/// A color that is being mixed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mixing {
    pub of: Of,
    pub mix: Mix,
    pub was: Rgb,
    /// The other design: all strengths on one disc, and not only the rim.
    pub disc: bool,
}

/// How far in the rim goes.
pub const INNER: f32 = 0.66;
pub const RINGS: usize = 8;

/// In the list of paints, after the plain ones.
pub fn row(rows: Rows, height: f32) -> El {
    let ink = |normal| rows.ink(Id::Own, normal);
    let chips = (0..6).map(|i| El::new(Node { width: px(10), ..default() }).fill(print(Mix { hue: 30.0 + 60.0 * i as f32, strength: 1.0, bright: 0.5 }.rgb())));
    let swatch = El::new(Node { height: px(26), padding: UiRect::all(px(3)), flex_shrink: 0.0, ..default() }).fill(INK).kids(chips);
    rows.row(Id::Own, height).kids([medium("Your own color", 26.0, ink(CREAM)), spring(), swatch, bold(thousands(PRICE), 24.0, ink(CREAM))])
}

fn circle(size: f32, left: f32, top: f32) -> Node {
    Node { position_type: PositionType::Absolute, left: px(left), top: px(top), width: px(size), height: px(size), border_radius: BorderRadius::MAX, ..default() }
}

/// The round part, `size` wide, with its mark.
fn round(rows: Rows, it: &Mixing, size: f32) -> El {
    const EDGE: f32 = 12.0;
    let (now, inside) = (it.mix.rgb(), size - EDGE * 2.0);
    let mut picture = El::new(circle(inside, EDGE, EDGE));
    picture.wheel = Some(it.disc);
    let half = inside / 2.0;
    let out = if it.disc { half * it.mix.strength * 0.94 } else { half * (1.0 + INNER) / 2.0 };
    let at = Vec2::splat(size / 2.0) + Vec2::from_angle((it.mix.hue - 90.0).to_radians()) * out;
    let wide = if it.disc { 34.0 } else { 46.0 };
    let mark = El::new(Node { border: UiRect::all(px(4)), ..circle(wide, at.x - wide / 2.0, at.y - wide / 2.0) }).fill(INK).edge(INK).kids([
        El::new(Node { border: UiRect::all(px(5)), ..circle(wide - 8.0, 0.0, 0.0) }).fill(print(now)).edge(CREAM),
    ]);
    let ring = El::new(Node { border: UiRect::all(px(6)), ..circle(size, 0.0, 0.0) }).edge(if rows.focused(Id::Rim) { ACCENT } else { EMPTY });
    let mut all = El::new(Node { width: px(size), height: px(size), flex_shrink: 0.0, ..default() }).spot(super::Spot::Item(Id::Rim)).kids([ring, picture]);
    if !it.disc {
        // Before and after, side by side in the middle.
        let hub = inside * INNER * 0.80;
        let side = |color: Rgb, word: &str, left: bool| {
            let whole = El::new(circle(hub, if left { 0.0 } else { -hub / 2.0 }, 0.0)).fill(print(color));
            El::new(Node { width: px(hub / 2.0), height: percent(100), overflow: Overflow::clip(), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() })
                .kids([whole, medium(word, 21.0, if is_light(color) { INK } else { CREAM })])
        };
        let node = Node { position_type: PositionType::Absolute, left: px((size - hub) / 2.0), top: px((size - hub) / 2.0), width: px(hub), height: px(hub), ..default() };
        all = all.kids([El::new(node).kids([side(it.was, "Before", true), side(now, "Now", false)])]);
    }
    all.kids([mark])
}

/// A bar of flat steps, and where on it one is.
fn bar(rows: Rows, id: Id, label: &str, share: f32, color: impl Fn(f32) -> Rgb) -> El {
    const STEPS: usize = 14;
    const WIDE: f32 = 336.0;
    let steps = (0..STEPS).map(|i| El::new(Node { width: px(WIDE / STEPS as f32), height: percent(100), ..default() }).fill(print(color(i as f32 / (STEPS - 1) as f32))));
    let mark = Node { position_type: PositionType::Absolute, left: px(4.0 + share * WIDE - 8.0), top: px(-3), width: px(16), height: px(42), border: UiRect::all(px(4)), ..default() };
    let track = El::new(Node { width: px(WIDE + 8.0), height: px(36), padding: UiRect::all(px(4)), ..default() })
        .fill(INK)
        .kids(steps)
        .kids([El::new(mark).fill(CREAM).edge(INK)]);
    let mut it = column(6.0).fill(if rows.focused(id) { ACCENT } else { Color::NONE }).spot(super::Spot::Item(id));
    it.node.padding = UiRect::new(px(14), px(14), px(4), px(12));
    it.kids([medium(label, 25.0, rows.ink(id, CREAM)), track])
}

/// The same for whatever gets a color.
fn picker(rows: Rows, it: &Mixing, size: f32) -> El {
    let Mixing { mix, was, disc, .. } = *it;
    let mut side = column(10.0);
    if disc {
        let half = |color: Rgb, word: &str| {
            El::new(Node { width: px(172), height: px(76), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() })
                .fill(print(color))
                .kids([medium(word, 21.0, if is_light(color) { INK } else { CREAM })])
        };
        let mut both = line(0.0).kids([half(was, "Before"), half(mix.rgb(), "Now")]);
        both.node.margin = UiRect::new(px(14), px(14), px(0), px(8));
        side = side.kids([both]);
    } else {
        side = side.kids([bar(rows, Id::Strength, "Strength", mix.strength, |strength| Mix { strength, ..mix }.rgb())]);
    }
    side = side.kids([bar(rows, Id::Bright, "Brightness", mix.bright, |bright| Mix { bright, ..mix }.rgb())]);
    let code = El::new(Node { width: px(150), height: px(42), padding: UiRect::axes(px(12), px(0)), align_items: AlignItems::Center, ..default() })
        .fill(if rows.focused(Id::HexCode) { INK } else { EMPTY })
        .kids([bold(format!("#{:06X}", mix.rgb()), 25.0, CREAM)]);
    let mut field = rows.row(Id::HexCode, 52.0).kids([medium("Code", 25.0, rows.ink(Id::HexCode, CREAM)), spring(), code]);
    field.node.padding = UiRect::axes(px(14), px(0));
    let mut all = line(26.0).kids([round(rows, it, size), side.kids([field])]);
    all.node.margin = UiRect::left(px(12));
    all
}

fn title(text: &str) -> El {
    let mut el = line(16.0).kids([bold(text, 23.0, ACCENT)]);
    el.node.width = percent(100);
    el.node.padding = UiRect::new(px(16), px(16), px(2), px(3));
    el.node.border = UiRect::bottom(px(2));
    el.edge(EMPTY)
}

fn how(it: &Mixing) -> El {
    let text = if it.disc { format!("{} takes the mark, and then the arrows move it", key("Enter")) } else { "Left and right to change".into() };
    medium(text, 20.0, DIM).inset()
}

/// In place of what is on the shelves.
pub fn paint(rows: Rows, it: &Mixing) -> El {
    panel(800.0).kids([
        title("Your own color"),
        space(6.0),
        picker(rows, it, 352.0),
        spring(),
        medium("One plain color for this car. Finish and stripes go on over it.", 20.0, DIM).inset(),
        how(it),
        rows.button(Id::PaintIt, &format!("Buy the wheel for {}", thousands(PRICE)), 30.0),
        rows.button(Id::Back, "Back", 30.0),
    ])
}

/// In place of everything that a driver wears: the colors of one thing, the ready-made ones first.
pub fn cloth(v: &View, rows: Rows, it: &Mixing, (slot, which): (Slot, usize)) -> Vec<El> {
    let part = v.settings.driver.part(slot);
    let ready = slot.palette();
    let chips = |from: usize, to: usize| {
        line(6.0).kids(ready[from..to].iter().map(|(_, color)| {
            let on = *color == it.was;
            let node = Node { width: px(50), height: px(38), padding: UiRect::all(px(if on { 4 } else { 0 })), ..default() };
            El::new(node).fill(if on { CREAM } else { Color::NONE }).kids([El::new(Node { width: percent(100), height: percent(100), ..default() }).fill(print(*color))])
        }))
    };
    let mut shelf = column(6.0).kids([chips(0, 13), chips(13, ready.len())]).fill(if rows.focused(Id::Ready) { ACCENT } else { Color::NONE });
    shelf.node.padding = UiRect::axes(px(12), px(8));
    let mut which = rows.choice(Id::Which, "Color", if which == 0 { "First of two" } else { "Second of two" });
    which.node.height = px(41);
    let list = panel(800.0).kids([
        title(&format!("{}: {}", slot.name(), part.name)),
        which,
        shelf,
        space(4.0),
        picker(rows, it, 340.0),
        spring(),
        how(it),
        rows.button(Id::Done, "Done", 30.0),
    ]);
    let portrait = portrait(v.settings).kids([spring(), rows.button(Id::Back, "Back", 30.0)]);
    let mut both = line(22.0).kids([list, portrait]);
    both.node.align_items = AlignItems::Stretch;
    vec![heading("DRIVER"), both]
}

impl Menu {
    /// With a color on the wheel, or without the wheel.
    pub(super) fn show_wheel(&mut self, mixing: Option<Mixing>, focus: Id) {
        if let Some(it) = mixing {
            crate::mixer::CLOTH.store(it.mix.rgb(), std::sync::atomic::Ordering::Relaxed);
        }
        (self.mixing, self.focus) = (mixing, Some(focus));
    }
}
