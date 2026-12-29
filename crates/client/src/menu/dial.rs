//! The wheel to mix a color on, in place of the list it was opened from: for the paint of the car in the shop, and for
//! clothes, hair and all else that can be dyed on the page of the driver, where the ready-made colors come first.
//!
//! Whatever gets the color shows it at once, also without having bought the wheel. Nobody else sees it before it is taken.
//! Which colors there are is in `protocol::dye`.

use bevy::prelude::*;
use protocol::dye::{self, Mix, Taken, is_light};

use super::{
    Ctx, Id,
    goods::pay,
    pages::{View, heading, portrait, print},
    ui::{El, INK, Rows, Spot, bold, column, line, medium, panel, space, spring},
};
use crate::{
    art::Rgb,
    audio::UiSound,
    finale::thousands,
    garage,
    hud::{ACCENT, CREAM, DIM, EMPTY},
    people::Slot,
    settings::Settings,
    shop::{self, Outfit},
    trim,
};

/// What gets the color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Of {
    Car,
    /// The first or second color of what a driver wears.
    Cloth(Slot, usize),
}

/// A color that is being mixed.
#[derive(Clone, Debug, PartialEq)]
pub struct Mixing {
    pub of: Of,
    pub mix: Mix,
    /// What comes of it. Until they turn anything it is the one they came with.
    pub color: Rgb,
    turned: bool,
    /// What is in the picture, and for how long. That is made anew for every color, so it follows in steps.
    worn: Rgb,
    since: f32,
    /// The code as it is being typed, and the last one that was read.
    pub typed: String,
    read: Rgb,
    /// Why it became another one.
    why: Option<Taken>,
}

/// The letters of a code.
pub const CODE: usize = 6;
/// How far in the rim goes.
pub const INNER: f32 = 0.66;
/// Seconds between two pictures of what gets the color.
const FOLLOWS: f32 = 0.1;

impl Mixing {
    fn new(of: Of, color: Rgb) -> Self {
        let color = dye::allowed(color);
        Self { of, mix: Mix::near(color), color, turned: false, worn: color, since: 0.0, typed: String::new(), read: color, why: None }
    }

    fn turn(&mut self, change: impl FnOnce(&mut Mix)) {
        change(&mut self.mix);
        (self.color, self.turned, self.why) = (self.mix.rgb(), true, None);
    }

    /// Puts it on for the picture.
    pub fn show(&self, outfit: &mut Outfit) {
        match self.of {
            Of::Car => outfit.wear.mix(self.worn),
            Of::Cloth(slot, which) if self.turned => outfit.driver.dye(slot, which, self.worn),
            Of::Cloth(..) => {}
        }
    }
}

/// What it has now.
fn now(s: &Settings, of: Of) -> Rgb {
    match of {
        Of::Car => trim::paint(s.outfit().wear, garage::paint(s.car)),
        Of::Cloth(slot, which) => s.driver.paint(slot, which),
    }
}

impl Ctx<'_> {
    pub(super) fn open_wheel(&mut self, of: Of) {
        // On with the one they mixed last, also if another paint is on.
        let own = self.settings.outfit().wear.own().filter(|_| of == Of::Car);
        self.menu.mixing = Some(Mixing::new(of, own.unwrap_or(now(&self.settings, of))));
        self.menu.asking = None;
        self.menu.focus = Some(Id::Rim);
        self.sounds.write(UiSound::Confirm);
    }

    /// Back to where it was opened. Paint is still on the wheel the next time.
    pub(super) fn close_wheel(&mut self) {
        let Some(it) = self.menu.mixing.take() else { return };
        self.menu.asking = None;
        self.menu.focus = Some(match it.of {
            Of::Car => Id::Goods(shop::ITEMS.iter().position(|i| std::ptr::eq(i, shop::wheel())).unwrap_or(0)),
            Of::Cloth(slot, which) => Id::Tint(slot, which),
        });
        let mut outfit = self.settings.outfit();
        if it.of == Of::Car && it.turned && outfit.wear.mixed().is_none() {
            outfit.wear.keep(it.color);
            self.settings.set_outfit(outfit);
        }
    }

    /// The same for whoever goes somewhere else from there.
    pub(super) fn leave_wheel(&mut self) {
        let focus = self.menu.focus;
        self.close_wheel();
        self.menu.focus = focus;
    }

    /// Left and right.
    pub(super) fn turn_color(&mut self, id: Id, by: i32) {
        let Some(it) = &mut self.menu.mixing else { return };
        let by = by as f32;
        it.turn(|mix| match id {
            Id::Rim => mix.hue = (mix.hue + 5.0 * by).rem_euclid(360.0),
            Id::Strength => mix.strength = (mix.strength + 0.05 * by).clamp(0.0, 1.0),
            _ => mix.bright = (mix.bright + 0.04 * by).clamp(0.0, 1.0),
        });
        self.menu.asking = None;
    }

    /// The mouse. Only what begins on the rim or a bar goes on from there.
    pub(super) fn drag_color(&mut self, id: Id, track: Rect, at: Vec2, begins: bool) {
        let (from, half) = (at - track.center(), track.width() / 2.0);
        let grabs = if id == Id::Rim { (INNER * 0.92..1.1).contains(&(from.length() / half)) } else { track.inflate(12.0).contains(at) };
        if begins && !grabs {
            self.menu.pressed = None;
            return;
        }
        let Some(it) = &mut self.menu.mixing else { return };
        let share = ((at.x - track.min.x) / track.width()).clamp(0.0, 1.0);
        it.turn(|mix| match id {
            Id::Rim => mix.hue = from.x.atan2(-from.y).to_degrees().rem_euclid(360.0),
            Id::Strength => mix.strength = share,
            _ => mix.bright = share,
        });
        self.menu.asking = None;
    }

    /// The first or the second color of it. What was mixed stays, if they may have it.
    pub(super) fn other_color(&mut self) {
        let Some(it) = &self.menu.mixing else { return };
        let Of::Cloth(slot, which) = it.of else { return };
        if it.turned && self.settings.has(shop::wheel()) {
            self.settings.driver.dye(slot, which, it.color);
        }
        let of = Of::Cloth(slot, 1 - which);
        self.menu.mixing = Some(Mixing::new(of, now(&self.settings, of)));
    }

    /// A ready-made color, which is on at once and free.
    pub(super) fn take_ready_made(&mut self, color: u8) {
        let Some(Of::Cloth(slot, which)) = self.menu.mixing.as_ref().map(|it| it.of) else { return };
        self.settings.driver.dye_ready_made(slot, which, color);
        self.menu.mixing = Some(Mixing::new(Of::Cloth(slot, which), self.settings.driver.paint(slot, which)));
        self.sounds.write(UiSound::Confirm);
    }

    /// The button under the wheel: buys it if they don't have it, once they are sure, and takes the color.
    pub(super) fn take_color(&mut self) {
        let Some(it) = self.menu.mixing.clone() else { return };
        let wheel = shop::wheel();
        let mut outfit = self.settings.outfit();
        let has = self.settings.has(wheel);
        if it.of != Of::Car && !it.turned {
            // Nothing was mixed.
        } else if !has && self.settings.spendable() < self.settings.price(wheel) {
            self.sounds.write(UiSound::Back);
            return;
        } else if !has && self.menu.asking.is_none() && self.settings.price(wheel) > 0 {
            self.menu.asking = Some(0);
            self.sounds.write(UiSound::Move);
            return;
        } else if has || self.settings.buy(wheel) {
            match it.of {
                Of::Car if has && !it.turned && outfit.has_on(wheel) => outfit.take_off(wheel),
                Of::Car => outfit.wear.mix(it.color),
                Of::Cloth(slot, which) => outfit.driver.dye(slot, which, it.color),
            }
            self.settings.set_outfit(outfit);
        }
        self.sounds.write(UiSound::Confirm);
        self.close_wheel();
    }

    /// Once a picture: reads the code that is typed, and lets what gets the color follow.
    pub(super) fn keep_wheel(&mut self, dt: f32) {
        let types = self.menu.typing() == Some(Id::HexCode);
        let Some(it) = &mut self.menu.mixing else { return };
        it.since += dt;
        if !types {
            if it.read != it.color || it.typed.is_empty() || it.typed.len() < CODE {
                (it.typed, it.read) = (format!("{:06X}", it.color), it.color);
            }
        } else if let Some(color) = shop::read_color(&it.typed).filter(|c| *c != it.read) {
            (it.read, it.mix, it.color, it.turned, it.why) = (color, Mix::near(color), dye::allowed(color), true, dye::taken(color));
            self.menu.asking = None;
        }
        let Some(it) = &mut self.menu.mixing else { return };
        if it.worn != it.color && it.since > FOLLOWS {
            (it.worn, it.since) = (it.color, 0.0);
        }
    }
}

// ------------------------------------------------------------------- Page

/// What the wheel looks like in the list of paints.
pub fn sample() -> Vec<Rgb> {
    (0..6).map(|i| Mix { hue: 30.0 + 60.0 * i as f32, strength: 1.0, bright: 0.5 }.rgb()).collect()
}

fn circle(size: f32, left: f32, top: f32) -> Node {
    Node { position_type: PositionType::Absolute, left: px(left), top: px(top), width: px(size), height: px(size), border_radius: BorderRadius::MAX, ..default() }
}

/// The rim, `size` wide, with its mark, and before and after side by side in the middle.
fn round(rows: Rows, it: &Mixing, before: Rgb, size: f32) -> El {
    const EDGE: f32 = 12.0;
    const MARK: f32 = 46.0;
    let inside = size - EDGE * 2.0;
    let mut picture = El::new(circle(inside, EDGE, EDGE)).spot(Spot::Track(Id::Rim));
    picture.wheel = true;
    let at = Vec2::splat(size / 2.0) + Vec2::from_angle((it.mix.hue - 90.0).to_radians()) * inside / 2.0 * (1.0 + INNER) / 2.0;
    let mark = El::new(Node { border: UiRect::all(px(4)), ..circle(MARK, at.x - MARK / 2.0, at.y - MARK / 2.0) }).fill(INK).edge(INK).kids([
        El::new(Node { border: UiRect::all(px(5)), ..circle(MARK - 8.0, 0.0, 0.0) }).fill(print(it.color)).edge(CREAM),
    ]);
    let ring = El::new(Node { border: UiRect::all(px(6)), ..circle(size, 0.0, 0.0) }).edge(if rows.focused(Id::Rim) { ACCENT } else { EMPTY });
    let hub = inside * INNER * 0.80;
    let side = |color: Rgb, word: &str, left: bool| {
        let whole = El::new(circle(hub, if left { 0.0 } else { -hub / 2.0 }, 0.0)).fill(print(color));
        El::new(Node { width: px(hub / 2.0), height: percent(100), overflow: Overflow::clip(), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() })
            .kids([whole, medium(word, 21.0, if is_light(color) { INK } else { CREAM })])
    };
    let node = Node { position_type: PositionType::Absolute, left: px((size - hub) / 2.0), top: px((size - hub) / 2.0), width: px(hub), height: px(hub), ..default() };
    El::new(Node { width: px(size), height: px(size), flex_shrink: 0.0, ..default() })
        .spot(Spot::Item(Id::Rim))
        .kids([ring, picture, El::new(node).kids([side(before, "Before", true), side(it.color, "Now", false)]), mark])
}

/// A bar of flat steps, and where on it one is.
fn bar(rows: Rows, id: Id, label: &str, share: f32, color: impl Fn(f32) -> Rgb) -> El {
    const STEPS: usize = 14;
    const WIDE: f32 = 336.0;
    let steps = (0..STEPS).map(|i| {
        // Each goes on a little under the next, or a small window has gaps between them.
        let last = i == STEPS - 1;
        let node = Node { width: px(WIDE / STEPS as f32 + if last { 0.0 } else { 2.0 }), margin: UiRect::right(px(if last { 0.0 } else { -2.0 })), height: percent(100), flex_shrink: 0.0, ..default() };
        El::new(node).fill(print(color(i as f32 / (STEPS - 1) as f32)))
    });
    let mark = Node { position_type: PositionType::Absolute, left: px(share * WIDE - 8.0), top: px(-7), width: px(16), height: px(42), border: UiRect::all(px(4)), ..default() };
    let track = El::new(Node { width: px(WIDE), height: percent(100), ..default() }).spot(Spot::Track(id)).kids(steps).kids([El::new(mark).fill(CREAM).edge(INK)]);
    let edge = El::new(Node { width: px(WIDE + 8.0), height: px(36), padding: UiRect::all(px(4)), ..default() }).fill(INK).kids([track]);
    let mut it = column(6.0).fill(if rows.focused(id) { ACCENT } else { Color::NONE }).spot(Spot::Item(id));
    it.node.padding = UiRect::new(px(14), px(14), px(4), px(12));
    it.kids([medium(label, 25.0, rows.ink(id, CREAM)), edge])
}

/// The same for whatever gets a color.
fn picker(rows: Rows, it: &Mixing, before: Rgb, size: f32) -> El {
    let mix = it.mix;
    let code = if rows.focused(Id::HexCode) { it.typed.clone() } else { format!("{:06X}", it.color) };
    let mut field = rows.field(Id::HexCode, "Code", &code, "", 150.0);
    field.node.padding = UiRect::axes(px(14), px(0));
    let mut all = line(26.0).kids([
        round(rows, it, before, size),
        column(10.0).kids([
            bar(rows, Id::Strength, "Strength", mix.strength, |strength| Mix { strength, ..mix }.rgb()),
            bar(rows, Id::Bright, "Brightness", mix.bright, |bright| Mix { bright, ..mix }.rgb()),
            field,
        ]),
    ]);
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

/// How it works, or why a code became another color.
fn how(it: &Mixing) -> El {
    let (text, color) = match it.why {
        None => ("Left and right to change", DIM),
        Some(Taken::Red) => ("That red is only for tail lights. This is the nearest to it", ACCENT),
        Some(Taken::Pink) => ("That pink is only for the ball. This is the nearest to it", ACCENT),
        Some(Taken::Dark) => ("That is as dark as the outlines. This is the nearest to it", ACCENT),
        Some(Taken::Strong) => ("That one would glow in the dark. This is the nearest to it", ACCENT),
    };
    medium(text, 20.0, color).inset()
}

/// What the wheel costs them, for those who don't have it.
pub fn terms(s: &Settings, asked: bool) -> String {
    let (wheel, price) = (shop::wheel(), s.price(shop::wheel()));
    let less = if price < wheel.price { ". Your plain paints count toward it" } else { "" };
    match price {
        _ if s.has(wheel) => "The wheel is yours, for every car and all clothes".into(),
        0 => "Your plain paints have paid for the wheel".into(),
        _ => pay(s, asked, price) + less,
    }
}

/// What the button under the wheel does.
fn button(v: &View, rows: Rows, takes: &str) -> El {
    let (s, wheel) = (v.settings, shop::wheel());
    let text = match s.price(wheel) {
        _ if s.has(wheel) => takes.into(),
        0 => "Take the wheel for free".into(),
        price if v.menu.asking.is_some() => format!("Buy it for {}?", thousands(price)),
        price => format!("Buy the wheel for {}", thousands(price)),
    };
    rows.button(Id::PaintIt, &text, 30.0)
}

/// In place of what is on the shelves.
pub fn paint(v: &View, rows: Rows, it: &Mixing) -> El {
    let on = v.settings.outfit().has_on(shop::wheel());
    panel(800.0).kids([
        title("Your own color"),
        space(6.0),
        picker(rows, it, now(v.settings, it.of), 352.0),
        spring(),
        medium("One plain color for this car. Finish and stripes go on over it.", 20.0, DIM).inset(),
        how(it),
        button(v, rows, if on && !it.turned { "Take it off" } else { "Paint it" }),
        rows.button(Id::Back, "Back", 30.0),
    ])
}

/// In place of everything that a driver wears: the colors of one thing, the ready-made ones first.
pub fn cloth(v: &View, rows: Rows, it: &Mixing, slot: Slot, which: usize) -> Vec<El> {
    let part = v.settings.driver.part(slot);
    let (pick, ready) = (v.settings.driver.pick(slot), slot.palette());
    let chips = |from: usize, to: usize| {
        line(6.0).kids((from..to).map(|i| {
            let id = Id::Chip(i as u8);
            let on = !it.turned && pick.own[which].is_none() && usize::from(pick.colors[which]) == i;
            let node = Node { width: px(50), height: px(38), padding: UiRect::all(px(if on || rows.focused(id) { 5 } else { 0 })), ..default() };
            let edge = if rows.focused(id) { ACCENT } else if on { CREAM } else { Color::NONE };
            El::new(node).fill(edge).spot(Spot::Item(id)).kids([El::new(Node { width: percent(100), height: percent(100), ..default() }).fill(print(ready[i].1))])
        }))
    };
    let mut shelf = column(6.0).kids([chips(0, 13), chips(13, ready.len())]);
    shelf.node.padding = UiRect::axes(px(12), px(8));
    let mut both = if part.color_count() > 1 { rows.choice(Id::Which, "Color", if which == 0 { "First of two" } else { "Second of two" }) } else { space(41.0) };
    both.node.height = px(41);
    let mut foot = vec![how(it)];
    if it.turned {
        foot.insert(0, medium(terms(v.settings, v.menu.asking.is_some()), 20.0, if v.settings.has(shop::wheel()) { DIM } else { ACCENT }).inset());
    }
    let list = panel(800.0).kids([title(&format!("{}: {}", slot.name(), part.name)), both, shelf, space(4.0), picker(rows, it, now(v.settings, it.of), 340.0), spring()]);
    let list = list.kids(foot).kids([if it.turned { button(v, rows, "Dye it") } else { rows.button(Id::PaintIt, "Done", 30.0) }]);
    let portrait = portrait(v.settings).kids([spring(), rows.button(Id::Back, "Back", 30.0)]);
    let mut both = line(22.0).kids([list, portrait]);
    both.node.align_items = AlignItems::Stretch;
    vec![heading("DRIVER"), both]
}
