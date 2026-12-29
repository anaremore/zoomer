//! The shop: tabs, what is on the open one, and how it looks on.
//!
//! What there is comes from `shop::ITEMS`, and where it goes from `Shelf::aisle`.

use bevy::prelude::*;
use sim::CarKind;

use super::{
    Ctx, Id, Menu, Screen, random_seed,
    pages::{View, heading, low, padlock, print, sort, tag},
    tuning,
    ui::{El, INK, Rows, Spot, bold, column, line, medium, panel, space, spring},
    dial,
};
use crate::{
    audio::UiSound,
    feats::{self, Feat},
    finale::thousands,
    hud::{ACCENT, CREAM, DIM, EMPTY},
    input::{Device, pad},
    net::Request,
    people::stage,
    binds::Press,
    preview,
    prompts::key,
    settings::{MatchSetup, Settings, car_key},
    shop::{self, Aisle, ITEMS, Item, Make, Shelf},
    speakers::Sound,
};

/// Which things are on the shelves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Mine,
    /// Not theirs yet, and they have the points for it.
    Afford,
}

impl Filter {
    pub const ALL: [Filter; 3] = [Filter::All, Filter::Mine, Filter::Afford];

    fn name(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::Mine => "Mine",
            Filter::Afford => "Can afford",
        }
    }

    fn takes(self, item: &Item, settings: &Settings) -> bool {
        match self {
            Filter::All => true,
            Filter::Mine => settings.has(item),
            Filter::Afford => !settings.has(item) && item.price > 0 && settings.price(item) <= settings.spendable() && settings.waits_for(item).is_none(),
        }
    }

    fn takes_bike(self, bike: CarKind, settings: &Settings) -> bool {
        match self {
            Filter::All => true,
            Filter::Mine => settings.owns(bike),
            Filter::Afford => !settings.owns(bike) && shop::price(bike).is_some_and(|p| p <= settings.spendable()),
        }
    }
}

/// One line of the list: what a group is called, or a thing by its place in `ITEMS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Group(Shelf),
    Thing(usize),
    Bike(CarKind),
}

impl Line {
    pub fn id(self) -> Option<Id> {
        match self {
            Line::Group(_) => None,
            Line::Thing(i) => Some(Id::Goods(i)),
            Line::Bike(bike) => Some(Id::Bike(bike)),
        }
    }
}

/// Lines that fit on the page at once.
pub const ROWS: usize = 10;
const HIGH: f32 = 43.0;

impl Menu {
    /// Puts out what the open tab and the filter ask for. Only then, so that nothing moves
    /// away under the hand of somebody who just bought it.
    pub(super) fn restock(&mut self, settings: &Settings) {
        self.stock.clear();
        self.mixing = None;
        for shelf in self.aisle.shelves() {
            let things = ITEMS.iter().enumerate().filter(|(_, i)| i.shelf() == shelf && self.filter.takes(i, settings));
            let mut things: Vec<_> = things.map(|(i, _)| Line::Thing(i)).collect();
            if shelf == Shelf::Bikes {
                things.extend(shop::BIKES.into_iter().filter(|b| self.filter.takes_bike(*b, settings)).map(Line::Bike));
            }
            // What they mix themselves is a plain color too, though it came later than those that move.
            let make = |l: &Line| if let Line::Thing(i) = l { Some(ITEMS[*i].make) } else { None };
            things.sort_by_key(|l| matches!(make(l), Some(Make::Living(..))));
            if !things.is_empty() {
                self.stock.push(Line::Group(shelf));
                self.stock.extend(things);
            }
        }
        self.scroll = 0;
        // There is always one to look at, if there is one.
        let bikes = self.stock.iter().filter_map(|l| if let Line::Bike(b) = l { Some(*b) } else { None });
        let bikes: Vec<_> = bikes.collect();
        self.ride = self.ride.filter(|b| bikes.contains(b)).or(bikes.first().copied());
    }

    fn open_aisle(&mut self, aisle: Aisle, settings: &Settings) {
        self.aisle = aisle;
        self.shelf = aisle.shelves().next().unwrap_or(self.shelf);
        self.asking = None;
        self.restock(settings);
    }

    /// The first thing of every group on the open tab.
    fn groups(&self) -> Vec<(Shelf, Id)> {
        let pairs = self.stock.windows(2);
        pairs.filter_map(|p| if let [Line::Group(shelf), thing] = p { Some((*shelf, thing.id()?)) } else { None }).collect()
    }

    /// What is on this shelf now, for scripts that go straight to something.
    pub(super) fn look_at(&mut self, item: &'static Item, settings: &Settings) {
        self.filter = Filter::All;
        self.open_aisle(item.shelf().aisle(), settings);
        self.shelf = item.shelf();
        self.looked = ITEMS.iter().position(|i| i.key == item.key);
        self.focus = self.looked.map(Id::Goods);
    }
}

/// The buttons that turn to another tab from anywhere on the page.
pub fn turns(button: usize, mixes: bool) -> Option<i32> {
    match button {
        // The paddles behind a wheel. They turn colors too.
        5 | 4 if mixes => None,
        5 | pad::LB => Some(-1),
        4 | pad::RB => Some(1),
        _ => None,
    }
}

impl Ctx<'_> {
    pub(super) fn enter_shop(&mut self) {
        // Straight to what is new.
        let new = self.settings.fresh.iter().find_map(|key| shop::find(key));
        self.menu.filter = Filter::All;
        let aisle = new.map_or(self.menu.aisle, |i| i.shelf().aisle());
        if self.menu.pauses() {
            (self.menu.asking, self.menu.ride, self.menu.scroll) = (None, None, 0);
            self.overlay(Some(super::Overlay::Shop), None);
        } else {
            self.go(Screen::Shop);
        }
        self.menu.open_aisle(aisle, &self.settings);
    }

    pub(super) fn open_aisle(&mut self, aisle: Aisle) {
        self.leave_wheel();
        self.menu.open_aisle(aisle, &self.settings);
    }

    pub(super) fn set_filter(&mut self, filter: Filter) {
        self.leave_wheel();
        self.menu.filter = filter;
        self.menu.restock(&self.settings);
    }

    /// To the tab beside this one. Whoever looks at things goes on doing so there.
    pub(super) fn turn(&mut self, by: i32) {
        let at = Aisle::ALL.iter().position(|a| *a == self.menu.aisle).unwrap_or(0) as i32;
        let count = Aisle::ALL.len() as i32;
        self.open_aisle(Aisle::ALL[(at + by).rem_euclid(count) as usize]);
        let first = self.menu.groups().first().copied();
        let to = match self.menu.focus {
            Some(Id::Goods(_) | Id::Bike(_) | Id::TryOut) => first.map_or(Id::Aisle(self.menu.aisle), |(_, id)| id),
            Some(Id::Aisle(_)) | None => Id::Aisle(self.menu.aisle),
            Some(other) => other,
        };
        if self.menu.focus == Some(to) {
            self.sounds.write(UiSound::Move);
        }
        self.focus(to);
    }

    /// From a thing to the group after or before its own, and on to the next tab.
    pub(super) fn next_group(&mut self, by: i32) {
        let here = |menu: &Menu| menu.groups().iter().position(|(shelf, _)| *shelf == menu.shelf);
        let to = here(&self.menu).and_then(|at| at.checked_add_signed(by as isize)).and_then(|at| self.menu.groups().get(at).copied());
        if let Some((_, to)) = to {
            return self.focus(to);
        }
        // The filter may have left nothing on some of them.
        for _ in Aisle::ALL {
            self.turn(by);
            let groups = self.menu.groups();
            if let Some((_, to)) = if by < 0 { groups.last() } else { groups.first() } {
                return self.focus(*to);
            }
        }
    }

    /// Drives a round with it on. What only shows at the end starts right before it.
    pub(super) fn try_out(&mut self) {
        // The meet goes on, and is no place for a round.
        if self.menu.pauses() || self.menu.mixing.is_some() {
            return;
        }
        if let Some(bike) = self.menu.ride {
            return self.test_ride(bike);
        }
        let Some(item) = self.menu.tried() else { return };
        self.sounds.write(UiSound::Confirm);
        let (mut setup, car) = (self.settings.solo, self.settings.car);
        setup.seed = random_seed();
        // Cut Up and meets have no ball, no end and no entrance to show them with. The others need a referee.
        let shows = matches!(item.shelf(), Shelf::Blast | Shelf::Moves | Shelf::Ball | Shelf::Trail | Shelf::Entrance);
        if (setup.is_cut_up() || setup.is_meet()) && shows || setup.is_getaway() || setup.is_downhill() || setup.road == sim::Road::Casino {
            setup = MatchSetup { road: default(), seed: setup.seed, ..default() };
        }
        match item.shelf() {
            Shelf::Blast | Shelf::Moves => self.game.begin_encore(setup, car),
            Shelf::Ball | Shelf::Trail => self.game.begin(MatchSetup { mode: sim::Mode::Golf, ..setup }, car, false),
            Shelf::Entrance => {
                self.game.begin(setup, car, false);
                // Also on an empty road, where nobody else waits for it.
                self.game.world.show_intro();
            }
            _ => self.game.begin(setup, car, false),
        }
        self.go(Screen::Playing);
        self.settings.trial = Some(item.key);
    }

    /// A round on a bike that may not be theirs. It never ends up on a leaderboard, so Cut Up, where
    /// every run may, is left out, and so are the modes that need a referee.
    fn test_ride(&mut self, bike: CarKind) {
        self.sounds.write(UiSound::Confirm);
        self.game.begin(MatchSetup { seed: random_seed(), ..to_ride(self.settings.solo) }, bike, false);
        self.go(Screen::Playing);
        self.settings.trial = Some(car_key(bike));
    }

    /// Back in front of what was tried on.
    pub(super) fn back_to_shop(&mut self) {
        let bike = shop::BIKES.into_iter().find(|b| self.settings.trial == Some(car_key(*b)));
        self.go(Screen::Shop);
        self.menu.ride = bike;
        self.menu.focus = bike.map(Id::Bike).or(self.menu.looked.map(Id::Goods));
    }

    /// Gets into a car that is theirs.
    pub(super) fn take(&mut self, car: CarKind) {
        self.settings.car = car;
        if self.lobby().is_some() {
            self.requests.write(Request::SetCar(car));
        }
        self.sounds.write(UiSound::Confirm);
    }

    /// Buys the car on the turntable, once they are sure.
    pub(super) fn buy_car(&mut self, car: CarKind) {
        let which = Some(usize::from(car.index()));
        if self.menu.asking != which && shop::price(car).is_some_and(|p| p <= self.settings.spendable()) {
            self.menu.asking = which;
            self.sounds.write(UiSound::Move);
        } else if self.settings.pay_for(car) {
            (self.menu.asking, self.menu.locked) = (None, None);
            self.take(car);
        } else {
            self.sounds.write(UiSound::Back);
        }
    }

    /// Buys a thing, puts it on or takes it off, whichever comes next.
    pub(super) fn choose(&mut self, which: usize) {
        let Some(item) = ITEMS.get(which) else { return };
        if matches!(item.make, Make::Own) {
            return self.open_wheel(dial::Of::Car);
        }
        let mut outfit = self.settings.outfit();
        if self.settings.has(item) && outfit.has_on(item) {
            outfit.take_off(item);
        } else if self.settings.has(item) {
            outfit.put_on(item);
        } else if item.price == 0 || self.settings.spendable() < item.price || self.settings.waits_for(item).is_some() {
            self.sounds.write(UiSound::Back);
            return;
        } else if self.menu.asking != Some(which) {
            self.menu.asking = Some(which);
            self.sounds.write(UiSound::Move);
            return;
        } else if self.settings.buy(item) {
            outfit.put_on(item);
        }
        self.menu.asking = None;
        self.settings.set_outfit(outfit);
        self.sounds.write(UiSound::Confirm);
    }
}

// ------------------------------------------------------------------- Page

/// Says that something was earned and not looked at yet.
pub fn new(focused: bool) -> El {
    let (fill, ink) = if focused { (INK, ACCENT) } else { (ACCENT, INK) };
    tag("NEW", fill, ink)
}

const BIKES: &str = "To ride on any course, in place of a car.";

pub fn page(v: &View, rows: Rows) -> Vec<El> {
    let (s, menu, open) = (v.settings, v.menu, v.menu.shelf);
    let fresh = |item: &Item| s.fresh.iter().any(|f| f == item.key);
    let tab = |id: Id, name: &str, on: bool, size: f32| {
        let node = Node { padding: UiRect::axes(px(14), px(2)), border: UiRect::bottom(px(5)), align_items: AlignItems::Center, column_gap: px(10), ..default() };
        El::new(node)
            .fill(if rows.focused(id) { ACCENT } else { Color::NONE })
            .edge(if on { ACCENT } else { Color::NONE })
            .spot(Spot::Item(id))
            .kids([bold(name, size, rows.ink(id, if on { CREAM } else { DIM }))])
    };
    let aisles = Aisle::ALL.map(|aisle| {
        let id = Id::Aisle(aisle);
        let el = tab(id, aisle.name(), menu.aisle == aisle, 32.0);
        let any = ITEMS.iter().any(|i| i.shelf().aisle() == aisle && fresh(i));
        if any { el.kids([new(rows.focused(id))]) } else { el }
    });
    let filters = Filter::ALL.map(|f| tab(Id::Filter(f), f.name(), menu.filter == f, 25.0));
    let on_pad = |button| v.names.marked(Device::Gamepad, Press::Button(button));
    let turn = if v.pad.is_some() { format!("{} {}", on_pad(pad::LB), on_pad(pad::RB)) } else { format!("{} {}", key("Q"), key("E")) };
    let mut tabs = panel(1442.0).kids([line(4.0)
        .kids(aisles)
        .kids([medium(turn, 20.0, DIM).inset(), spring(), medium("Show", 20.0, DIM)])
        .kids(filters)]);
    tabs.node.padding = UiRect::new(px(14), px(20), px(8), px(8));

    let shown = menu.stock.iter().skip(menu.scroll).take(ROWS).map(|l| match l {
        Line::Group(shelf) => group(s, *shelf),
        Line::Thing(i) => thing(v, rows, *i, fresh(&ITEMS[*i])),
        Line::Bike(b) => bike(v, rows, *b),
    });
    let mut goods = column(0.0);
    goods.node.flex_grow = 1.0;
    // As tall as a full one, so the page never jumps.
    goods.node.height = px(ROWS as f32 * HIGH);
    goods = match menu.filter {
        _ if !menu.stock.is_empty() => goods.kids(shown),
        Filter::Afford => goods.kids([space(12.0), medium("Nothing more to buy on this tab right now.", 24.0, CREAM).inset()]),
        _ => goods.kids([space(12.0), medium("Nothing on this tab is yours yet.", 24.0, CREAM).inset()]),
    };
    let list = panel(800.0).kids([
        line(10.0).kids([goods, bar(menu)]),
        spring(),
        medium(if open == Shelf::Bikes { BIKES } else { "Only looks and sounds. Nothing in here makes you any faster." }, 20.0, DIM).inset(),
        if menu.pauses() {
            rows.waiting("Everybody here sees at once what you put on", 26.0)
        } else if menu.tried().is_some() || menu.ride.is_some() {
            let key = if v.pad.is_some() { on_pad(pad::X) } else { key("T") };
            rows.row(Id::TryOut, 45.0).kids([
                bold(if menu.ride.is_some() { "Take it for a free ride" } else { "Try it for free" }, 30.0, rows.ink(Id::TryOut, CREAM)),
                spring(),
                medium(key, 25.0, rows.ink(Id::TryOut, DIM)),
            ])
        } else {
            rows.waiting("Try it for free", 30.0)
        },
        rows.button(Id::Back, "Back", 30.0),
    ]);

    let list = menu.mixing.as_ref().map_or(list, |it| dial::paint(v, rows, it));
    let mut both = line(22.0).kids([list, picture(v, rows, open)]);
    both.node.align_items = AlignItems::Stretch;
    let points = format!("{} style points", thousands(s.style_points));
    let mut title = line(34.0).kids([heading("SHOP"), bold(points, 44.0, ACCENT).shadow(3.0)]);
    title.node.align_items = AlignItems::Center;
    vec![title, tabs, both]
}

/// The heading of a group.
fn group(s: &Settings, shelf: Shelf) -> El {
    let (all, own) = match shelf {
        Shelf::Bikes => (shop::BIKES.len(), shop::BIKES.into_iter().filter(|b| s.owns(*b)).count()),
        _ => (shelf.items().count(), shelf.items().filter(|i| s.has(i)).count()),
    };
    let count = if own == 0 { String::new() } else { format!("{own} of {all} yours") };
    let mut el = line(16.0).kids([bold(shelf.name(), 23.0, ACCENT), spring(), medium(count, 18.0, DIM)]);
    el.node = Node {
        width: percent(100),
        height: px(HIGH),
        flex_shrink: 0.0,
        padding: UiRect::new(px(16), px(16), px(0), px(3)),
        border: UiRect::bottom(px(2)),
        align_items: AlignItems::End,
        ..el.node
    };
    el.edge(EMPTY)
}

fn thing(v: &View, rows: Rows, i: usize, fresh: bool) -> El {
    let (s, item, id) = (v.settings, &ITEMS[i], Id::Goods(i));
    let ink = |normal| rows.ink(id, normal);
    let row = rows.row(id, HIGH).kids([medium(item.name, 26.0, ink(CREAM))]);
    let row = if fresh { row.kids([new(rows.focused(id))]) } else { row };
    let row = row.kids([spring(), swatch(item)]);
    if s.has(item) {
        let on = s.outfit().has_on(item);
        row.kids([bold(if on { "On" } else { "Yours" }, 24.0, ink(if on { ACCENT } else { CREAM }))])
    } else if let Some(feat) = feats::behind(item) {
        let far = if feat.goal > 1 { progress(feat, s) } else { "Earn it".into() };
        row.kids([bold(far, 24.0, ink(DIM)), padlock(ink(DIM))])
    } else if s.waits_for(item).is_some() {
        row.kids([bold(thousands(s.price(item)), 24.0, ink(DIM)), padlock(ink(DIM))])
    } else if v.menu.asking == Some(i) {
        row.kids([bold(format!("Buy for {}?", thousands(s.price(item))), 24.0, ink(CREAM))])
    } else {
        let enough = s.spendable() >= s.price(item);
        row.kids([bold(thousands(s.price(item)), 24.0, ink(if enough { CREAM } else { DIM }))])
    }
}

fn bike(v: &View, rows: Rows, bike: CarKind) -> El {
    let (s, id, price) = (v.settings, Id::Bike(bike), shop::price(bike).unwrap_or(0));
    let ink = |normal| rows.ink(id, normal);
    let (word, color) = match () {
        _ if s.car == bike && s.owns(bike) => ("Yours, and in use".into(), ACCENT),
        _ if s.owns(bike) => ("Yours".into(), CREAM),
        _ if v.menu.asking == Some(usize::from(bike.index())) => (format!("Buy for {}?", thousands(price)), CREAM),
        _ => (thousands(price), if s.spendable() >= price { CREAM } else { DIM }),
    };
    rows.row(id, HIGH).kids([medium(bike.spec().name, 26.0, ink(CREAM)), spring(), bold(word, 24.0, ink(color))])
}

fn progress(feat: &Feat, s: &Settings) -> String {
    format!("{} / {}", feat.done(s), feat.goal)
}

/// How much of the list is in view, and where.
fn bar(menu: &Menu) -> El {
    let all = menu.stock.len().max(1) as f32;
    let share = |lines: f32| percent((lines / all).min(1.0) * 100.0);
    let track = El::new(Node { width: px(6), height: px(ROWS as f32 * HIGH), flex_shrink: 0.0, ..default() });
    if menu.stock.len() <= ROWS {
        return track;
    }
    let node = Node { position_type: PositionType::Absolute, top: share(menu.scroll as f32), width: px(6), height: share(ROWS as f32), ..default() };
    track.fill(EMPTY).kids([El::new(node).fill(DIM)])
}

/// How it looks on, and what choosing it does.
fn picture(v: &View, rows: Rows, open: Shelf) -> El {
    let (s, menu) = (v.settings, v.menu);
    let on_driver = open.on_driver();
    let (wide, high) = if on_driver { stage::SIZE } else { preview::SHOP_SIZE };
    // Below it is one more row about the car itself.
    let tall = if menu.aisle == Aisle::Car { 346.0 } else { preview::SHOP_SIZE.1 };
    let mut picture = El::new(Node {
        width: px(wide * tall / high),
        height: px(tall),
        flex_shrink: 0.0,
        align_self: AlignSelf::Center,
        ..default()
    });
    (picture.driver, picture.goods) = (on_driver, !on_driver);
    let tried = v.menu.tried().or(menu.mixing.as_ref().map(|_| shop::wheel()));
    let (name, blurb) = match v.menu.ride {
        Some(bike) => (bike.spec().name, bike.spec().blurb),
        None => tried.map_or((open.name(), about(open)), |i| (i.name, i.blurb)),
    };
    let hint = match (tried, s.car) {
        _ if menu.mixing.is_some() => dial::terms(s, menu.asking.is_some()),
        _ if let Some(bike) = v.menu.ride => match shop::price(bike) {
            _ if s.owns(bike) && s.car == bike => "You are riding it".into(),
            _ if s.owns(bike) => "Yours. Choose it to ride it".into(),
            Some(price) => pay(s, v.menu.asking.is_some(), price),
            None => String::new(),
        },
        (Some(Item { make: Make::Sound(Sound::Bass(_)), .. }), CarKind::ShotCaller) => format!("{} has more speakers than this already", CarKind::ShotCaller.spec().name),
        (_, car) if open == Shelf::Wheels && car.is_bike() => "Bikes keep their own wheels".into(),
        // Paint that moves is all there is to see.
        (Some(_), _) if open == Shelf::Finish && matches!(s.outfit().wear.on(Shelf::Paint), Some(Item { make: Make::Living(..), .. })) => {
            "Your paint moves by itself, and takes no finish".into()
        }
        (Some(item), _) => offer(s, v.menu.asking.is_some(), item),
        _ if v.menu.stock.is_empty() => String::new(),
        _ => "Move down to try things on".into(),
    };
    // What is on the car stays on this one, so here is the way to the others.
    let mut whose = match menu.aisle {
        Aisle::Car | Aisle::Extras => rows.choice(Id::Car, sort(s.car), s.car.spec().name),
        Aisle::Driver | Aisle::Ball => rows.waiting("The same in every car", 27.0),
        Aisle::Bikes => space(0.0),
    };
    whose.node.height = px(48);
    let mut show = panel(620.0).kids([
        picture,
        whose,
    ]).kids((menu.aisle == Aisle::Car).then(|| low(tuning::way(v, rows)))).kids([
        bold(name, 28.0, CREAM).inset(),
        medium(blurb, 20.0, DIM).wrap(550.0).inset(),
        medium(hint, 20.0, ACCENT).wrap(550.0).inset(),
    ]);
    let locked = tried.filter(|i| !s.has(i)).and_then(feats::behind);
    if let Some(feat) = locked.filter(|f| f.goal > 1) {
        let share = percent(feat.done(s) as f32 * 100.0 / feat.goal as f32);
        let full = El::new(Node { width: share, height: percent(100), ..default() }).fill(ACCENT);
        let track = El::new(Node { width: px(420), height: px(12), ..default() }).fill(EMPTY).kids([full]);
        show = show.kids([line(16.0).kids([track, bold(progress(feat, s), 22.0, CREAM)]).inset()]);
    }
    show
}

/// What choosing this does now, or what to do for it.
fn offer(s: &Settings, asked: bool, item: &'static Item) -> String {
    if matches!(item.make, Make::Own) {
        return if s.has(item) { "Yours. Choose it to mix a color" } else { "Choose it to mix a color. Looking is free" }.into();
    }
    if s.has(item) {
        let on = s.outfit().has_on(item);
        return if on { "You have it on. Choose it to take it off" } else { "Yours. Choose it to put it on" }.into();
    }
    if let Some(feat) = feats::behind(item) {
        return format!("To earn it: {}", feat.text);
    }
    if let Some(car) = s.waits_for(item) {
        return format!("Win {} first, and this is for sale", car.spec().name);
    }
    pay(s, asked, item.price)
}

/// Why nobody can pay with what they have bet.
pub const ON_TABLE: &str = "Those points are on a table. Come back with them, if you can";

/// The same words in the shop and where one sets up a round.
pub fn pay(s: &Settings, asked: bool, price: u32) -> String {
    let short = price.checked_sub(s.style_points);
    let bet = price > s.spendable();
    let price = thousands(price);
    match short {
        Some(short) if short > 0 => format!("{} points to go. Near misses, cuts and slides pay", thousands(short)),
        _ if bet => ON_TABLE.into(),
        _ if asked => format!("Choose it again to pay {price} style points"),
        _ => format!("Choose it to buy it for {price} style points"),
    }
}

/// What a shelf is about, for those who have not looked at anything yet.
fn about(shelf: Shelf) -> &'static str {
    match shelf {
        Shelf::Paint => "Your car wears it in matches too",
        Shelf::Finish => "How the paint is put on",
        Shelf::Stripes => "Goes on over any paint",
        Shelf::Wheels => "Four at a time",
        Shelf::Glow => "Light under your car",
        Shelf::Plate => "Your own letters stay on it",
        Shelf::Ball => "It keeps its color. These are marks on it",
        Shelf::Trail => "What your ball leaves behind",
        Shelf::Glasses => "The first thing anybody sees of you",
        Shelf::Clothes => "Dyed on the Driver page",
        Shelf::Moves => "For the end of a good round",
        Shelf::Horn => "They sound as you look at them",
        Shelf::Bobble => "It lives on your dashboard and feels every bump",
        Shelf::Buddy => "Company for the roof of your car",
        Shelf::Smoke => "From your back wheels in every slide",
        Shelf::Sound => "Not in your ears only",
        Shelf::Entrance => "How you get to the grid, before every round",
        Shelf::Bikes => "Two wheels, and a rider who hangs on",
        Shelf::Blast => "What happens when your ball drops, or at the line of a race",
    }
}

/// The colors of a thing that is mostly a color.
fn swatch(item: &Item) -> El {
    let colors = match item.make {
        Make::Paint(color) | Make::Living(color, _) => vec![color],
        Make::Own => dial::sample(),
        Make::Smoke(crate::epic::smoke::Smoke { color: Some(color), .. }) => vec![color],
        Make::Glow(colors) => colors.to_vec(),
        Make::Plate(look) => vec![look.base, look.ink],
        Make::Sound(Sound::Bass(it)) => vec![it.wood, it.ring],
        _ => vec![],
    };
    let mut el = El::new(Node { height: px(26), flex_shrink: 0.0, ..default() });
    // On ink, so that no color gets lost on the highlight.
    el.node.padding = UiRect::all(px(if colors.is_empty() { 0 } else { 3 }));
    let part = |c: crate::art::Rgb| El::new(Node { width: px(if colors.len() > 1 { 16 } else { 30 }), ..default() }).fill(print(c));
    el.fill(if colors.is_empty() { Color::NONE } else { INK }).kids(colors.iter().map(|c| part(*c)))
}

/// Where a bike is ridden that may not be theirs: where they were last, unless that has rules or carts of its own.
fn to_ride(solo: MatchSetup) -> MatchSetup {
    if solo.is_apart() || solo.is_putt() { default() } else { solo }
}
