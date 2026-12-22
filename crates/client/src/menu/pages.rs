//! What each menu looks like. Pure: state in, description out.

use bevy::prelude::*;
use protocol::Gate;
use sim::{CarKind, CarSpec, Mode};
use wheel::Telemetry;

use super::{
    Id, Knob, LIST_ROWS, Menu, Page, Tab, lobby_id,
    ui::{El, INK, Live, Rows, Spot, bold, column, dot, line, medium, panel, space, spring, talking},
};
use crate::{
    SPACINGS,
    hud::{ACCENT, CREAM, DIM, EMPTY, PANEL, PINK},
    flyover, preview,
    net::{Find, Player, Room, Session, Status},
    people::{Slot, cast, stage},
    voice::{NO_MIC, Voice},
    finale::thousands,
    shop::{ITEMS, Item, Make, Shelf},
    settings::{MatchSetup, PLAYER_COLORS, Settings, Units},
};

pub struct View<'a> {
    pub page: Page,
    pub menu: &'a Menu,
    pub settings: &'a Settings,
    pub session: &'a Session,
    pub voice: &'a Voice,
    /// What is being typed for the others to read.
    pub draft: &'a str,
    pub wheel: &'a Telemetry,
    /// The gamepad, if there is one.
    pub pad: Option<&'a str>,
}

pub fn build(v: &View) -> El {
    let rows = Rows(v.menu.focus);
    let content = match v.page {
        Page::Main => main_menu(rows),
        Page::Setup => setup(v, rows),
        Page::Driver => driver(v.settings, rows),
        Page::Shop => shop(v, rows),
        Page::Hello => hello(v, rows),
        Page::Door => door(v, rows),
        Page::NewLobby => new_lobby(v, rows),
        Page::Locked => locked(v, rows),
        Page::Board => board(v, rows),
        Page::Connecting => connecting(v, rows),
        Page::Room => v.session.room.as_ref().map_or(vec![], |r| room(v, r, rows)),
        Page::Results => v.session.room.as_ref().map_or(vec![], |r| results(v, r, rows)),
        Page::Settings => settings(v, rows),
        Page::Pause => pause(v, rows),
    };
    let hint = if v.wheel.device.is_some() {
        "Mouse or arrow keys, Enter, Esc      Wheel: red dial to move, plus and minus to change, X to choose, O to go back"
    } else if v.pad.is_some() {
        "Mouse, arrow keys or left stick to move      Enter or A to choose      Esc or B to go back"
    } else {
        "Mouse or arrow keys to move      Enter to choose      Esc to go back"
    };
    El::new(Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Start,
        padding: UiRect::new(px(90), px(60), px(24), px(70)),
        row_gap: px(14),
        ..default()
    })
    // Paused play needs to look stopped; the bot's drive is a backdrop already.
    .fill(if v.page == Page::Pause || v.menu.over_play() { PANEL.with_alpha(0.45) } else { Color::NONE })
    .kids(content)
    .kids([El::new(Node {
        position_type: PositionType::Absolute,
        left: px(90),
        bottom: px(24),
        padding: UiRect::axes(px(12), px(2)),
        ..default()
    })
    .fill(PANEL)
    .kids([medium(hint, 18.0, CREAM)])])
}

fn heading(text: &str) -> El {
    bold(text, 88.0, CREAM).shadow(5.0)
}

fn main_menu(rows: Rows) -> Vec<El> {
    vec![
        // The full stop is the ball.
        El::new(Node { align_items: AlignItems::End, column_gap: px(14), ..default() }).kids([
            bold("ZOOMER", 190.0, CREAM).shadow(9.0),
            column(0.0).kids([dot(48.0, PINK), space(66.0)]),
        ]),
        panel(470.0).kids([
            rows.button(Id::Solo, "Play solo", 46.0),
            rows.button(Id::Multiplayer, "Multiplayer", 46.0),
            rows.button(Id::OpenDriver, "Driver", 46.0),
            rows.button(Id::Shop, "Shop", 46.0),
            rows.button(Id::OpenSettings, "Settings", 46.0),
            rows.button(Id::Quit, "Quit", 46.0),
        ]),
    ]
}

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Golf => "Golf",
        Mode::Race => "Race",
    }
}

fn mode_rule(mode: Mode) -> &'static str {
    match mode {
        Mode::Golf => "Get the ball in the hole. Every hit adds 5 seconds.",
        Mode::Race => "No ball. First car to the end of the road wins.",
    }
}

fn density_name(setup: &MatchSetup) -> &'static str {
    match SPACINGS.get(setup.density).map(|s| s.1) {
        Some("light") => "Light",
        Some("medium") => "Medium",
        Some("heavy") => "Heavy",
        Some("none") => "None",
        _ => "Unknown",
    }
}

/// The film of the course, with a map of it in the corner.
fn course_picture(setup: &MatchSetup, height: f32) -> El {
    let share = height / flyover::SIZE.1;
    let size = Vec2::new(190.0, 62.0) * share.max(0.8);
    let spot = |p: Vec2, wide: f32, color: Color| {
        let mut el = dot(wide, color);
        el.node.position_type = PositionType::Absolute;
        el.node.left = px(p.x + 14.0 - wide / 2.0);
        el.node.top = px(p.y + 14.0 - wide / 2.0);
        el
    };
    let line = flyover::map(setup, size);
    let ends = [(line[0], 11.0, CREAM), (line[line.len() - 1], 15.0, ACCENT)];
    let map = El::new(Node {
        position_type: PositionType::Absolute,
        right: px(10),
        bottom: px(10),
        width: px(size.x + 28.0),
        height: px(size.y + 28.0),
        ..default()
    })
    .fill(PANEL)
    .kids(line.iter().map(|p| spot(*p, 5.0, CREAM)))
    .kids(ends.map(|(p, wide, color)| spot(p, wide, color)));
    let mut el = El::new(Node {
        width: px(flyover::SIZE.0 * share),
        height: px(height),
        flex_shrink: 0.0,
        align_self: AlignSelf::Center,
        ..default()
    });
    el.film = true;
    el.kids([map])
}

/// What the course is like, in one line.
fn course_facts(setup: &MatchSetup, units: Units) -> String {
    let length = units.course(sim::COURSE_LENGTH);
    let blurb = setup.road.blurb();
    match setup.mode {
        Mode::Golf => format!("{blurb}.  Par {}, {length}", sim::PAR),
        Mode::Race => format!("{blurb}.  {length}"),
    }
}

fn pattern(v: &View) -> &'static str {
    if v.settings.same_traffic { "The same" } else { "Different" }
}

fn setup(v: &View, rows: Rows) -> Vec<El> {
    let s = &v.settings.solo;
    let round = panel(780.0).kids([
        course_picture(s, flyover::SIZE.1),
        rows.choice(Id::Road, "Course", s.road.name()),
        medium(course_facts(s, v.settings.units), 20.0, DIM).inset(),
        rows.choice(Id::Mode, "Mode", mode_name(s.mode)),
        medium(mode_rule(s.mode), 20.0, DIM).inset(),
        rows.choice(Id::Density, "Traffic", density_name(s)),
        rows.choice(Id::Pattern, "Traffic each round", pattern(v)),
    ]);
    let car = panel(620.0).kids(car_picker(v, rows, preview::SIZE.1, true)).kids([
        spring(),
        rows.button(Id::Start, "Start", 46.0),
        rows.button(Id::Back, "Back", 30.0),
    ]);
    let mut both = line(22.0).kids([round, car]);
    both.node.align_items = AlignItems::Stretch;
    vec![heading("PLAY SOLO"), both]
}

/// What the bars compare, each as one number where more is better.
const STRENGTHS: [(&str, fn(&CarSpec) -> f32); 5] = [
    ("Speed", |s| s.top_speed),
    ("Acceleration", |s| s.push),
    ("Grip", |s| s.grip),
    ("Hitting power", |s| s.power),
    // On a log scale, or the 12 t bus would flatten every other car to nothing.
    ("Toughness", |s| s.mass.ln()),
];

/// 0 for the lowest car in the garage, 1 for the highest.
fn standing(car: CarKind, strength: fn(&CarSpec) -> f32) -> f32 {
    let all = CarKind::ALL.map(|c| strength(&c.spec()));
    let low = all.iter().copied().fold(f32::MAX, f32::min);
    let high = all.iter().copied().fold(f32::MIN, f32::max);
    if high > low { ((strength(&car.spec()) - low) / (high - low)).clamp(0.0, 1.0) } else { 1.0 }
}

/// The car itself, turning slowly.
fn car_picture(height: f32) -> El {
    let share = height / preview::SIZE.1;
    let mut el = El::new(Node {
        width: px(preview::SIZE.0 * share),
        height: px(height),
        flex_shrink: 0.0,
        align_self: AlignSelf::Center,
        ..default()
    });
    el.car = true;
    el
}

/// The car's name to step through, what it is like, and how it compares.
fn car_picker(v: &View, rows: Rows, height: f32, compare: bool) -> Vec<El> {
    let settings = v.settings;
    let (car, locked) = v.menu.car(settings);
    let spec = car.spec();
    let bars = STRENGTHS.map(|(name, strength)| {
        // The lowest car still shows a stub, so the bar doesn't look broken.
        let share = 0.1 + 0.9 * standing(car, strength);
        let label = match name {
            "Speed" => format!("{name}  {}", settings.units.speed(spec.top_speed)),
            _ => name.into(),
        };
        let label =
            El::new(Node { width: px(170), ..default() }).kids([medium(label, 20.0, CREAM)]);
        let mut el = line(12.0).kids([
            label,
            El::new(Node { flex_grow: 1.0, height: px(12), ..default() }).fill(EMPTY).kids([
                El::new(Node { width: percent(share * 100.0), height: percent(100), ..default() })
                    .fill(ACCENT),
            ]),
        ]);
        el.node.height = px(26);
        el
    });
    let mut bars = column(0.0).kids(bars);
    bars.node.padding = UiRect::new(px(16), px(16), px(2), px(6));
    let mut all = vec![
        car_picture(height),
        rows.choice(Id::Car, "Car", &if locked { format!("{}  (locked)", spec.name) } else { spec.name.into() }),
        medium(if locked { "Steal one from traffic and finish in it to keep it" } else { spec.blurb }, 20.0, if locked { ACCENT } else { DIM }).inset(),
    ];
    if compare {
        all.push(bars);
    }
    all
}

impl El {
    /// Lines small print up with the labels in the rows around it.
    fn inset(mut self) -> Self {
        self.node.margin = UiRect::left(px(16));
        self
    }
}

/// Pick somebody ready-made, or change them piece by piece.
fn driver(settings: &Settings, rows: Rows) -> Vec<El> {
    let who = &settings.driver;
    let person = &cast::CAST[who.voice as usize];
    let own = cast::ready_made(who).is_none();
    let slots = Slot::ALL.map(|slot| {
        let part = who.part(slot);
        let mut row = rows.choice(Id::Part(slot), slot.name(), part.name);
        row.node.height = px(41);
        row.node.width = auto();
        row.node.flex_grow = 1.0;
        let swatches = (0..2).map(|i| {
            let id = Id::Tint(slot, i);
            let mut el = El::new(Node {
                width: px(52),
                height: px(41),
                padding: UiRect::all(px(if rows.focused(id) { 5 } else { 8 })),
                flex_shrink: 0.0,
                ..default()
            });
            if i < part.color_count() {
                let color = El::new(Node { width: percent(100), height: percent(100), ..default() })
                    .fill(print(who.paint(slot, i)))
                    .spot(Spot::Arrow(id, 1));
                el = el
                    .fill(if rows.focused(id) { ACCENT } else { Color::NONE })
                    .spot(Spot::Item(id))
                    .kids([color]);
            }
            el
        });
        line(4.0).kids([row]).kids(swatches)
    });
    let name = if own { "Your own" } else { person.name };
    let clothes = panel(800.0)
        .kids([rows.choice(Id::Preset, "Driver", name)])
        .kids(slots)
        .kids([medium("Left and right to change. Enter for the colors.", 18.0, DIM).inset()]);
    let mut portrait = portrait(settings);
    portrait = portrait.kids([
        spring(),
        rows.button(Id::Randomize, "Surprise me", 30.0),
        rows.button(Id::Back, "Back", 30.0),
    ]);
    let mut both = line(22.0).kids([clothes, portrait]);
    both.node.align_items = AlignItems::Stretch;
    vec![heading("DRIVER"), both]
}

/// What style points buy: a row of shelves, what is on the open one, and how it looks.
fn shop(v: &View, rows: Rows) -> Vec<El> {
    let (s, open) = (v.settings, v.menu.shelf);
    let shelves = Shelf::ALL.map(|shelf| {
        let id = Id::Shelf(shelf);
        El::new(Node {
            padding: UiRect::axes(px(13), px(2)),
            border: UiRect::bottom(px(5)),
            ..default()
        })
        .fill(if rows.focused(id) { ACCENT } else { Color::NONE })
        .edge(if open == shelf { ACCENT } else { Color::NONE })
        .spot(Spot::Item(id))
        .kids([bold(shelf.name(), 28.0, rows.ink(id, if open == shelf { CREAM } else { DIM }))])
    });
    let mut tabs = panel(1442.0).kids([line(4.0).kids(shelves)]);
    tabs.node.padding = UiRect::new(px(14), px(20), px(8), px(8));

    let outfit = s.outfit();
    let goods = ITEMS.iter().enumerate().filter(|(_, i)| i.shelf() == open).map(|(i, item)| {
        let id = Id::Goods(i);
        let ink = |normal| rows.ink(id, normal);
        let state = if s.has(item) {
            let on = outfit.has_on(item);
            bold(if on { "On" } else { "Yours" }, 25.0, ink(if on { ACCENT } else { CREAM }))
        } else if v.menu.asking == Some(i) {
            bold(format!("Buy for {}?", thousands(item.price)), 25.0, ink(CREAM))
        } else {
            let enough = s.style_points >= item.price;
            bold(thousands(item.price), 25.0, ink(if enough { CREAM } else { DIM }))
        };
        rows.row(id, 50.0).kids([medium(item.name, 27.0, ink(CREAM)), spring()]).kids([swatch(item), state])
    });
    let mut goods = column(2.0).kids(goods);
    // Every shelf is as tall as the fullest, so the page never jumps.
    goods.node.min_height = px(362);
    let list = panel(800.0).kids([
        goods,
        spring(),
        medium("Only looks and sounds. Nothing in here makes you any faster.", 20.0, DIM).inset(),
        rows.button(Id::Back, "Back", 30.0),
    ]);

    let on_driver = matches!(open, Shelf::Clothes | Shelf::Moves);
    let (wide, high) = if on_driver { stage::SIZE } else { preview::SHOP_SIZE };
    let mut picture = El::new(Node {
        width: px(wide * preview::SHOP_SIZE.1 / high),
        height: px(preview::SHOP_SIZE.1),
        flex_shrink: 0.0,
        align_self: AlignSelf::Center,
        ..default()
    });
    (picture.driver, picture.goods) = (on_driver, !on_driver);
    let (name, blurb, hint) = match v.menu.tried() {
        Some(item) => (item.name, item.blurb, offer(s, v.menu.asking.is_some(), item)),
        None => (open.name(), about(open), "Move down to try things on.".into()),
    };
    let hint = if open == Shelf::Wheels && s.car == CarKind::Taxi { "The taxi keeps its own wheels.".into() } else { hint };
    let show = panel(620.0).kids([
        picture,
        bold(name, 28.0, CREAM).inset(),
        medium(blurb, 20.0, DIM).inset(),
        medium(hint, 20.0, ACCENT).inset(),
    ]);
    let mut both = line(22.0).kids([list, show]);
    both.node.align_items = AlignItems::Stretch;

    let points = format!("{} style points", thousands(s.style_points));
    let mut title = line(34.0).kids([heading("SHOP"), bold(points, 44.0, ACCENT).shadow(3.0)]);
    title.node.align_items = AlignItems::Center;
    vec![title, tabs, both]
}

/// What choosing this does now.
fn offer(s: &Settings, asked: bool, item: &'static Item) -> String {
    let price = thousands(item.price);
    if s.has(item) {
        let on = s.outfit().has_on(item);
        return if on { "You have it on. Choose it to take it off." } else { "Yours. Choose it to put it on." }.into();
    }
    match item.price.checked_sub(s.style_points) {
        Some(short) if short > 0 => format!("{} points to go. Near misses and slides pay.", thousands(short)),
        _ if asked => format!("Choose it again to pay {price}."),
        _ => format!("Choose it to buy it for {price}."),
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
        Shelf::Clothes => "Dyed on the Driver page",
        Shelf::Moves => "For the end of a good round",
        Shelf::Horn => "They sound as you look at them",
    }
}

/// The colors of a thing that is mostly a color.
fn swatch(item: &Item) -> El {
    let colors = match item.make {
        Make::Paint(color) => vec![color],
        Make::Glow(colors) => colors.to_vec(),
        Make::Plate(look) => vec![look.base, look.ink],
        _ => vec![],
    };
    let mut el = El::new(Node { height: px(26), flex_shrink: 0.0, ..default() });
    // On ink, so that no color gets lost on the highlight.
    el.node.padding = UiRect::all(px(if colors.is_empty() { 0 } else { 3 }));
    let part = |c: crate::art::Rgb| El::new(Node { width: px(if colors.len() > 1 { 16 } else { 30 }), ..default() }).fill(print(c));
    el.fill(if colors.is_empty() { Color::NONE } else { INK }).kids(colors.iter().map(|c| part(*c)))
}

/// Who is driving? Asked once, before the main menu.
fn hello(v: &View, rows: Rows) -> Vec<El> {
    let who = &v.settings.driver;
    let name = cast::ready_made(who).map_or("Your own", |i| cast::CAST[i].name);
    let note = match v.menu.missing(v.settings) {
        Some(Id::Name) => "Everyone sees your name, on the course and on the scoreboard.",
        Some(_) => "And something for the license plate. Up to 8 letters and numbers.",
        None => "You can change all of this later, and dress your driver.",
    };
    let form = panel(800.0).kids([
        rows.field(Id::Name, "Name", &v.settings.player_name, "Type your name", 380.0),
        rows.field(Id::Plate, "License plate", &v.menu.plate, "Type anything", 380.0),
        rows.choice(Id::Preset, "Driver", name),
        rows.button(Id::Randomize, "Surprise me", 30.0),
        space(8.0),
        medium(note, 21.0, DIM).inset(),
        spring(),
        rows.button(Id::Meet, "Let's go", 46.0),
        rows.button(Id::Quit, "Quit", 30.0),
    ]);
    let mut both = line(22.0).kids([form, portrait(v.settings)]);
    both.node.align_items = AlignItems::Stretch;
    vec![heading("WHO'S DRIVING?"), both]
}

/// The driver, and what they are like.
fn portrait(settings: &Settings) -> El {
    let who = &settings.driver;
    let person = &cast::CAST[who.voice as usize];
    let own = cast::ready_made(who).is_none();
    let mut picture = El::new(Node {
        width: px(stage::SIZE.0),
        height: px(stage::SIZE.1),
        flex_shrink: 0.0,
        align_self: AlignSelf::Center,
        ..default()
    });
    picture.driver = true;
    let talks = if own { format!("Talks like {}", person.name) } else { person.name.into() };
    panel(480.0).kids([
        picture,
        bold(talks, 28.0, CREAM).inset(),
        medium(person.attitude, 20.0, DIM).wrap(420.0).inset(),
    ])
}

/// Bad news, in the server's own plain words.
fn problem(session: &Session) -> Option<El> {
    let text = session.error.as_ref()?;
    let mut el = panel(640.0).edge(PINK);
    el.node.padding = UiRect::axes(px(20), px(10));
    Some(el.kids([medium(text, 24.0, CREAM).wrap(590.0)]))
}

/// Outside any room: open one or join one.
fn door(v: &View, rows: Rows) -> Vec<El> {
    let listing = &v.session.listing;
    let mut own = panel(490.0).kids([
        rows.field(Id::Name, "Your name", &v.settings.player_name, "Player", 260.0),
        space(10.0),
    ]);
    own = if listing.may_create || listing.find != Find::Online {
        own.kids([rows.button(Id::NewLobby, "Open a lobby", 40.0)])
    } else if listing.gate != Gate::Open {
        own
    } else {
        let full = listing.players >= listing.max_players;
        let why = if full { "The server is full right now" } else { "No new lobbies on this server" };
        own.kids([rows.waiting("Open a lobby", 40.0), medium(why, 20.0, DIM).inset()])
    };
    if listing.gate == Gate::Open {
        own = own.kids([
            space(10.0),
            rows.field(Id::Code, "Room code", &v.menu.code, "from a friend", 260.0),
            if v.menu.code.is_empty() {
                rows.waiting("Join", 40.0)
            } else {
                rows.button(Id::Join, "Join", 40.0)
            },
        ]);
    }
    own = own.kids([spring(), rows.button(Id::Back, "Back", 30.0)]);
    let mut both = line(22.0).kids([lobbies(v, rows), own]);
    both.node.align_items = AlignItems::Stretch;
    let mut all = vec![heading("MULTIPLAYER"), both];
    all.extend(problem(v.session));
    all
}

fn padlock(color: Color) -> El {
    let part = |left: f32, top: f32, width: f32, height: f32| Node {
        position_type: PositionType::Absolute,
        left: px(left),
        top: px(top),
        width: px(width),
        height: px(height),
        ..default()
    };
    let shackle = Node {
        border: UiRect::new(px(3), px(3), px(3), px(0)),
        border_radius: BorderRadius::top(px(7)),
        ..part(3.0, 0.0, 14.0, 12.0)
    };
    El::new(Node { width: px(20), height: px(24), flex_shrink: 0.0, ..default() })
        .kids([El::new(shackle).edge(color), El::new(part(0.0, 11.0, 20.0, 13.0)).fill(color)])
}

/// Every lobby on the server, as it is right now.
fn lobbies(v: &View, rows: Rows) -> El {
    let listing = &v.session.listing;
    let all = &listing.lobbies;
    let cell = |width: f32, el: El| {
        El::new(Node { width: px(width), flex_shrink: 0.0, overflow: Overflow::clip(), ..default() }).kids([el])
    };
    let shown = all.iter().skip(v.menu.scroll).take(LIST_ROWS).filter_map(|l| {
        let id = lobby_id(l)?;
        let full = l.players >= l.seats;
        let dim = rows.ink(id, DIM);
        let ink = rows.ink(id, if full { DIM } else { CREAM });
        let state = match l.players {
            _ if l.playing => "Playing",
            0 => "Empty",
            _ if full => "Full",
            _ => "Waiting",
        };
        let road = sim::Road::from_index(l.road);
        let lock = if l.locked { padlock(ink) } else { El::new(default()) };
        Some(rows.row(id, 52.0).kids([
            cell(22.0, lock),
            cell(370.0, bold(&l.name, 25.0, ink)),
            cell(140.0, medium(road.name(), 21.0, dim)),
            cell(58.0, medium(mode_name(l.mode.into()), 21.0, dim)),
            cell(84.0, medium(state, 21.0, dim)),
            spring(),
            bold(format!("{}/{}", l.players, l.seats), 25.0, ink),
        ]))
    });
    let mut list = El::new(Node {
        width: percent(100),
        height: px(LIST_ROWS as f32 * 52.0),
        flex_direction: FlexDirection::Column,
        ..default()
    })
    .fill(EMPTY.with_alpha(0.35));
    let note = |t: &str| medium(t, 24.0, CREAM).wrap(780.0).inset();
    list = match &listing.find {
        Find::Looking => list.kids([space(12.0), note("Looking for lobbies...")]),
        Find::Offline(why) => list.kids([
            space(12.0),
            note(why),
            medium("Trying again every few seconds", 20.0, DIM).inset(),
        ]),
        Find::Online if listing.gate != Gate::Open => {
            let password = &v.menu.password;
            let (word, ink) = match listing.gate {
                _ if listing.checking => ("Checking...", DIM),
                Gate::Wrong => (protocol::Refusal::WrongPassword.text(), PINK),
                Gate::TooMany => (protocol::Refusal::TooManyGuesses.text(), PINK),
                _ => ("Ask whoever runs it", DIM),
            };
            let mut lead = line(12.0).kids([padlock(CREAM), medium("This server needs a password", 24.0, CREAM)]);
            lead.node.padding = UiRect::axes(px(16), px(0));
            list.kids([
                space(14.0),
                lead,
                space(8.0),
                rows.field(Id::Password, "Password", &hidden(password), "", 480.0),
                medium(word, 20.0, ink).inset(),
                space(8.0),
                if password.is_empty() || listing.checking {
                    rows.waiting("Go in", 46.0)
                } else {
                    rows.button(Id::Unlock, "Go in", 46.0)
                },
            ])
        }
        Find::Online if all.is_empty() => {
            list.kids([space(12.0), note("Nobody has a lobby yet. Open one, and others will find it here.")])
        }
        Find::Online => list.kids(shown),
    };
    let count = match all.len() {
        0 => String::new(),
        n if n <= LIST_ROWS && listing.more == 0 => "Choose one to join".into(),
        n => {
            let first = v.menu.scroll;
            let last = (first + LIST_ROWS).min(n);
            format!("{} to {last} of {}", first + 1, n + listing.more as usize)
        }
    };
    let mut facts = Vec::new();
    if listing.max_players > 0 {
        facts.push(format!("{} of {} players", listing.players, listing.max_players));
    }
    facts.extend(listing.ping_ms.map(|ms| format!("{ms:.0} ms")));
    let house = &listing.house;
    let name = if house.name.is_empty() { "Lobbies" } else { &house.name };
    // Room for the widest letters.
    let size = if name.chars().count() > 14 { 26.0 } else { 34.0 };
    let mut title =
        line(16.0).kids([bold(name, size, CREAM), spring(), medium(facts.join("   "), 20.0, DIM)]);
    title.node.padding = UiRect::axes(px(16), px(0));
    let mut panel = panel(930.0).kids([title]);
    if !house.welcome.is_empty() {
        panel = panel.kids([medium(&house.welcome, 21.0, CREAM).wrap(890.0).inset()]);
    }
    panel.kids([list, medium(count, 20.0, DIM).inset()])
}

fn new_lobby(v: &View, rows: Rows) -> Vec<El> {
    let usual = protocol::default_lobby_name(&v.settings.player_name);
    let mut fields = vec![rows.field(Id::LobbyName, "Name", &v.menu.lobby_name, &usual, 480.0)];
    if v.session.listing.house.passwords {
        fields.push(rows.field(Id::Password, "Password", &hidden(&v.menu.password), "none, so anyone can join", 480.0));
    }
    let mut all = vec![
        heading("NEW LOBBY"),
        panel(760.0).kids(fields).kids([
            medium("Everyone on the server sees the lobby in the list.", 20.0, DIM).inset(),
            space(10.0),
            rows.button(Id::Create, "Open the lobby", 46.0),
            rows.button(Id::Back, "Back", 30.0),
        ]),
    ];
    all.extend(problem(v.session));
    all
}

fn locked(v: &View, rows: Rows) -> Vec<El> {
    let lobby = v.session.listing.lobbies.iter().find(|l| l.code == v.menu.wanted);
    let name = lobby.map_or(format!("Room {}", v.menu.wanted), |l| l.name.clone());
    let mut title = line(16.0).kids([padlock(CREAM), bold(name, 27.0, CREAM)]);
    title.node.padding = UiRect::axes(px(16), px(0));
    let mut all = vec![
        heading("PASSWORD"),
        panel(760.0).kids([
            title,
            space(6.0),
            rows.field(Id::Password, "Password", &hidden(&v.menu.password), "", 480.0),
            space(10.0),
            if v.menu.password.is_empty() {
                rows.waiting("Join", 46.0)
            } else {
                rows.button(Id::Unlock, "Join", 46.0)
            },
            rows.button(Id::Back, "Back", 30.0),
        ]),
    ];
    all.extend(problem(v.session));
    all
}

/// Somebody may be looking over the player's shoulder.
fn hidden(password: &str) -> String {
    "*".repeat(password.chars().count())
}

const KEYS: [&str; 5] = ["1234567890", "qwertyuiop", "asdfghjkl'", "zxcvbnm,.?", "-_!@:/&()+"];

/// Letters to choose one by one, for those who hold a gamepad or a wheel.
fn board(v: &View, rows: Rows) -> Vec<El> {
    let Some(board) = v.menu.board else { return vec![] };
    let (title, text) = match board.field {
        Id::Name => ("YOUR NAME", v.settings.player_name.clone()),
        Id::Plate => ("LICENSE PLATE", v.menu.plate.clone()),
        Id::Server => ("SERVER ADDRESS", v.settings.server.clone()),
        Id::Code => ("ROOM CODE", v.menu.code.clone()),
        Id::LobbyName => ("LOBBY NAME", v.menu.lobby_name.clone()),
        Id::Password => ("PASSWORD", hidden(&v.menu.password)),
        _ => ("SAY", v.draft.into()),
    };
    let key = |id: Id, text: String, width: f32| {
        let mut el = rows.row(id, 62.0).kids([bold(text, 32.0, rows.ink(id, CREAM))]);
        el.node.width = px(width);
        el.node.padding = UiRect::ZERO;
        el.node.justify_content = JustifyContent::Center;
        if rows.focused(id) { el } else { el.fill(EMPTY.with_alpha(0.55)) }
    };
    let letters = KEYS.map(|row| {
        line(6.0).kids(row.chars().map(|c| {
            let shown = if board.capitals { c.to_ascii_uppercase() } else { c };
            key(Id::Key(c), shown.into(), 74.0)
        }))
    });
    let typed = El::new(Node {
        width: px(794),
        height: px(58),
        padding: UiRect::axes(px(14), px(0)),
        align_items: AlignItems::Center,
        // The end stays in view.
        justify_content: if text.chars().count() > 34 { JustifyContent::End } else { JustifyContent::Start },
        overflow: Overflow::clip(),
        ..default()
    })
    .fill(INK)
    .kids([
        bold(text, 32.0, CREAM),
        El::new(Node { width: px(3), height: px(28), margin: UiRect::left(px(3)), flex_shrink: 0.0, ..default() })
            .fill(PINK)
            .spot(Spot::Live(Live::Caret)),
    ]);
    let last = line(6.0).kids([
        key(Id::Shift, if board.capitals { "abc" } else { "ABC" }.into(), 154.0),
        key(Id::Key(' '), "Space".into(), 314.0),
        key(Id::Erase, "Erase".into(), 154.0),
        key(Id::Done, "Done".into(), 154.0),
    ]);
    let mut keys = column(6.0).kids([typed, space(4.0)]).kids(letters).kids([last]);
    keys.node.padding = UiRect::left(px(6));
    vec![heading(title), panel(846.0).kids([keys])]
}

fn connecting(v: &View, rows: Rows) -> Vec<El> {
    vec![
        heading("CONNECTING"),
        panel(700.0).kids([
            medium("Looking for the server", 28.0, CREAM).inset(),
            medium(&v.settings.server, 20.0, DIM).wrap(640.0).inset(),
            space(10.0),
            rows.button(Id::Leave, "Cancel", 36.0),
        ]),
    ]
}

fn print(rgb: u32) -> Color {
    Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

fn player_color(index: u8) -> Color {
    print(PLAYER_COLORS[index as usize % PLAYER_COLORS.len()].1)
}

/// The last things said, and a line to type in. `height` is for what was said.
fn chat_box(v: &View, rows: Rows, width: f32, height: f32) -> El {
    let mut said = El::new(Node {
        width: percent(100),
        height: px(height),
        flex_direction: FlexDirection::Column,
        // The newest is at the bottom, and what doesn't fit goes off the top.
        justify_content: JustifyContent::End,
        overflow: Overflow::clip(),
        padding: UiRect::axes(px(16), px(4)),
        row_gap: px(2),
        ..default()
    })
    .fill(EMPTY.with_alpha(0.35));
    let lines = &v.session.chat;
    if lines.is_empty() {
        said = said.kids([medium("Nobody has said anything yet", 20.0, DIM)]);
    }
    said = said.kids(lines[lines.len().saturating_sub(8)..].iter().map(|l| {
        let mut words = medium(&l.text, 21.0, CREAM).wrap(width);
        (words.node.flex_shrink, words.node.flex_basis, words.node.flex_grow) = (1.0, px(0), 1.0);
        let mut row = line(10.0).kids([bold(&l.name, 21.0, player_color(l.color)), words]);
        row.node.align_items = AlignItems::Start;
        row.node.flex_shrink = 0.0;
        row
    }));
    panel(width).kids([said, rows.field(Id::Say, "Say", v.draft, "Press T to write", width - 130.0)])
}

/// A word on a small label, next to a name.
fn tag(text: &str, fill: Color, ink: Color) -> El {
    El::new(Node { padding: UiRect::axes(px(8), px(0)), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() })
        .fill(fill)
        .kids([bold(text, 15.0, ink)])
}

fn seat(v: &View, player: Option<&Player>, room: &Room, rows: Rows) -> El {
    let slot = El::new(Node {
        width: percent(100),
        height: px(66),
        padding: UiRect::axes(px(16), px(0)),
        align_items: AlignItems::Center,
        column_gap: px(14),
        ..default()
    })
    .fill(EMPTY.with_alpha(0.55));
    let Some(p) = player else {
        return slot.kids([dot(26.0, EMPTY), medium("Open seat", 24.0, DIM)]);
    };
    // The others' voices can be turned down or off right here.
    let id = Id::Person(p.id);
    let tuned = v.voice.tuned(p.id);
    let slot = if v.settings.voice && v.session.house.voice && p.id != room.you {
        let row = rows.row(id, 66.0);
        if rows.focused(id) { row } else { row.fill(EMPTY.with_alpha(0.55)) }
    } else if p.id == room.you {
        slot.fill(EMPTY)
    } else {
        slot
    };
    let volume = match tuned {
        t if t.muted => "muted".into(),
        t if t.volume != 1.0 => format!("voice {}", percents(t.volume)),
        _ => String::new(),
    };
    let talks = if p.id == room.you { v.voice.is_sending() } else { v.voice.is_talking(p.id) };
    let mut notes = vec![p.car.spec().name];
    notes.extend((!volume.is_empty()).then_some(&*volume));
    let mut name = line(10.0).kids([bold(&p.name, 27.0, rows.ink(id, CREAM))]);
    if p.id == room.you {
        name = name.kids([tag("YOU", CREAM, INK)]);
    }
    if p.id == room.host {
        // Its own color would vanish on a row that has focus.
        let (fill, ink) = if rows.focused(id) { (INK, ACCENT) } else { (ACCENT, INK) };
        name = name.kids([tag("HOST", fill, ink)]);
    }
    let state = if !p.connected {
        medium("Offline", 22.0, rows.ink(id, DIM))
    } else if p.ready {
        bold("Ready", 24.0, rows.ink(id, ACCENT))
    } else if p.id == room.host {
        medium("", 22.0, DIM)
    } else {
        medium("Not ready", 22.0, rows.ink(id, DIM))
    };
    slot.kids([
        dot(26.0, player_color(p.color)),
        column(-4.0).kids([
            name,
            medium(notes.join("   "), 18.0, rows.ink(id, DIM)),
        ]),
        spring(),
        if talks { talking(rows.ink(id, ACCENT)) } else { El::new(default()) },
        state,
    ])
}

/// The host starts the match once everyone else who is still here is ready.
pub fn can_start(room: &Room) -> bool {
    room.players.iter().all(|p| p.id == room.host || p.ready || !p.connected)
}

fn room(v: &View, room: &Room, rows: Rows) -> Vec<El> {
    let host = room.you == room.host;
    let alone = room.players.iter().filter(|p| p.connected).count() < 2;
    let me = room.players.iter().find(|p| p.id == room.you);
    let s = &room.setup;
    let seats = (room.seats as usize).max(room.players.len());
    let house = &v.session.house;

    let people = panel(660.0).kids([
        line(20.0).kids([
            column(-6.0).kids([
                medium("Room code", 22.0, DIM),
                medium(
                    if room.locked { "Friends need the password too" } else { "Tell your friends" },
                    18.0,
                    DIM,
                ),
            ]),
            spring(),
            bold(room.code.to_uppercase(), 100.0, ACCENT),
        ]),
        column(6.0).kids((0..seats).map(|i| seat(v, room.players.get(i), room, rows))),
        space(4.0),
        medium(
            format!("{} of {seats} players   {:.0} ms", room.players.len(), v.session.ping_ms),
            20.0,
            DIM,
        ),
    ]);

    let color = me.map_or("", |p| PLAYER_COLORS[p.color as usize % PLAYER_COLORS.len()].0);
    let mut options = panel(660.0).kids([rows.stepper(
        Id::Color,
        "Your color",
        [
            dot(26.0, me.map_or(DIM, |p| player_color(p.color))),
            bold(capital(color), 27.0, rows.ink(Id::Color, CREAM)),
        ],
    )])
    .kids(car_picker(v, rows, if host { 84.0 } else { 130.0 }, false));
    let fact = |label: &str, value: String| {
        let mut el = line(16.0).kids([medium(label, 27.0, DIM), spring(), bold(value, 27.0, CREAM)]);
        el.node.padding = UiRect::axes(px(16), px(0));
        el.node.height = px(54);
        el
    };
    let hear = || fact("Voices in the match", if house.voice { hear_name(room.hear) } else { "Off here" }.into());
    options = if host {
        // Where the server leaves no choice, there is nothing to step through.
        let choice = |id: Id, label: &str, value: &str, bits: u8, count: usize| {
            let some = (0..count).filter(|i| bits >> i & 1 == 1).count() > 1;
            if some { rows.choice(id, label, value) } else { fact(label, value.into()) }
        };
        options.kids([
            choice(Id::Mode, "Mode", mode_name(s.mode), house.modes, 2),
            choice(Id::Road, "Course", s.road.name(), house.courses, sim::Road::ALL.len()),
            choice(Id::Density, "Traffic", density_name(s), house.traffic, protocol::SPACINGS.len()),
            rows.choice(Id::Pattern, "Traffic each round", pattern(v)),
            if house.voice { rows.choice(Id::Hear, "Voices in the match", hear_name(room.hear)) } else { hear() },
        ])
    } else {
        options.kids([
            fact("Mode", mode_name(s.mode).into()),
            fact("Course", s.road.name().into()),
            fact("Traffic", density_name(s).into()),
            hear(),
        ])
    };
    options = options.kids([medium(mode_rule(s.mode), 20.0, DIM).inset(), space(8.0)]);
    options = options.kids([if !host {
        let ready = me.is_some_and(|p| p.ready);
        rows.button(Id::Ready, if ready { "Not ready yet" } else { "I'm ready" }, 46.0)
    } else if can_start(room) {
        rows.button(Id::StartMatch, "Start", 46.0)
    } else {
        rows.waiting("Waiting for players", 38.0)
    }]);
    if !host {
        let when = match v.session.starts_in {
            _ if room.hosted() => "The host starts the match".into(),
            Some(left) => format!("Starts in {:.0}", left.ceil()),
            None if alone => "Waiting for at least one more player".into(),
            None => "The match starts when everyone is ready".into(),
        };
        options = options.kids([medium(when, 20.0, if v.session.starts_in.is_some() { ACCENT } else { DIM }).inset()]);
    }
    options = options.kids([rows.button(Id::Leave, "Leave the room", 30.0)]);

    let mut side_by_side = line(22.0);
    side_by_side.node.align_items = AlignItems::Start;
    let mut left = column(14.0).kids([people]);
    if house.chat {
        // Bad news needs some of the room.
        let height = if v.session.error.is_some() { 80.0 } else { 124.0 };
        left = left.kids([chat_box(v, rows, 660.0, height)]);
    }
    let words: Vec<&str> = [&house.name, &house.welcome].into_iter().map(|t| &**t).filter(|t| !t.is_empty()).collect();
    // Both together are as high as the name alone.
    let mut all = vec![bold(&room.name, if words.is_empty() { 64.0 } else { 46.0 }, CREAM).shadow(5.0)];
    if !words.is_empty() {
        let mut strip = line(0.0).fill(PANEL).kids([medium(words.join("   "), 20.0, CREAM).wrap(1310.0)]);
        strip.node.width = Val::Auto;
        strip.node.align_self = AlignSelf::Start;
        strip.node.padding = UiRect::axes(px(16), px(0));
        all.push(strip);
    }
    all.push(side_by_side.kids([left.kids(problem(v.session)), options]));
    all
}

fn hear_name(hear: protocol::Hear) -> &'static str {
    match hear {
        protocol::Hear::Everyone => "Everyone",
        protocol::Hear::Nearby => "Nearby cars",
        protocol::Hear::Off => "Off",
    }
}

fn percents(share: f32) -> String {
    format!("{:.0}%", share * 100.0)
}

fn capital(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

/// Best first. Golf goes by score and Race by time. Whoever did not finish comes
/// after everyone who did, and players with no result at all come last.
pub fn ranking(players: &[Player], mode: Mode) -> Vec<&Player> {
    let mut sorted: Vec<&Player> = players.iter().collect();
    sorted.sort_by(|a, b| match (&a.result, &b.result) {
        (Some(x), Some(y)) => {
            let by_time = x.time.total_cmp(&y.time);
            let order = match mode {
                Mode::Golf => x.score.total_cmp(&y.score).then(by_time),
                Mode::Race => by_time,
            };
            y.holed.cmp(&x.holed).then(order)
        }
        (a, b) => b.is_some().cmp(&a.is_some()),
    });
    sorted
}

fn results(v: &View, room: &Room, rows: Rows) -> Vec<El> {
    let golf = room.setup.mode == Mode::Golf;
    let cell = |width: f32, el: El| {
        El::new(Node { width: px(width), justify_content: JustifyContent::End, ..default() }).kids([el])
    };
    let strip = |place: El, name: Vec<El>, cells: Vec<El>| {
        El::new(Node {
            width: percent(100),
            height: px(62),
            padding: UiRect::axes(px(16), px(0)),
            align_items: AlignItems::Center,
            column_gap: px(14),
            ..default()
        })
        .kids([El::new(Node { width: px(40), ..default() }).kids([place])])
        .kids(name)
        .kids([spring()])
        .kids(cells)
    };
    let small = |t: &str| medium(t, 21.0, DIM);
    let titles = if golf {
        vec![
            cell(120.0, small("Time")),
            cell(120.0, small("Strokes")),
            cell(120.0, small("Style")),
            cell(150.0, small("Score")),
        ]
    } else {
        vec![cell(150.0, small("Time"))]
    };
    let mut header = strip(small(""), vec![small("")], titles);
    header.node.height = px(34);

    let sorted = ranking(&room.players, room.setup.mode);
    let winner = sorted.first().filter(|p| p.result.is_some_and(|r| r.holed));
    let table = sorted.iter().enumerate().map(|(i, p)| {
        let finished = p.result.filter(|r| r.holed);
        // Only the winner's row stands out.
        let first = finished.is_some() && i == 0;
        let place = finished.map_or("-".into(), |_| (i + 1).to_string());
        let mut name = vec![dot(26.0, player_color(p.color)), bold(&p.name, 30.0, CREAM)];
        if p.id == room.you {
            name.push(small("you"));
        }
        let value = |t: String| medium(t, 28.0, CREAM);
        let best = |t: String| bold(t, 36.0, if first { ACCENT } else { CREAM });
        let cells = match finished {
            None => vec![medium("Did not finish", 24.0, DIM)],
            Some(r) if golf => vec![
                cell(120.0, value(format!("{:.1}", r.time))),
                cell(120.0, value(r.strokes.to_string())),
                cell(
                    120.0,
                    value(if r.style_strokes > 0 { format!("-{}", r.style_strokes) } else { "0".into() }),
                ),
                cell(150.0, best(format!("{:.1}", r.score))),
            ],
            Some(r) => vec![cell(150.0, best(format!("{:.1}", r.time)))],
        };
        strip(bold(place, 34.0, if first { ACCENT } else { CREAM }), name, cells)
            .fill(EMPTY.with_alpha(if first { 0.9 } else { 0.4 }))
    });
    let title = match winner {
        Some(p) if p.id == room.you => "YOU WIN!".into(),
        Some(p) => format!("{} wins", p.name).to_uppercase(),
        None => "NOBODY FINISHED".into(),
    };
    // Wide enough for the longest name in the widest letters.
    let width = if golf { 1240.0 } else { 860.0 };
    let mut actions = panel(520.0);
    actions = if room.you == room.host {
        actions.kids([rows.button(Id::Rematch, "Rematch", 46.0)])
    } else if !room.hosted() {
        let ready = room.players.iter().any(|p| p.id == room.you && p.ready);
        let when = match v.session.starts_in {
            Some(left) => format!("Starts in {:.0}", left.ceil()),
            None => "Goes on when everyone wants to".into(),
        };
        actions.kids([
            rows.button(Id::Ready, if ready { "Wait, not yet" } else { "Play again" }, 46.0),
            medium(when, 20.0, DIM).inset(),
        ])
    } else {
        actions.kids([medium("Waiting for the host to start again", 24.0, CREAM).inset(), space(4.0)])
    };
    vec![
        bold(&title, if title.chars().count() > 14 { 70.0 } else { 88.0 }, CREAM).shadow(5.0),
        panel(width).kids([header]).kids(table).kids([
            space(2.0),
            medium(
                if golf {
                    "Score is time plus 5 seconds a stroke. Style takes strokes off. Lowest wins."
                } else {
                    "Seconds to the end of the road. Fastest wins."
                },
                20.0,
                DIM,
            )
            .inset(),
        ]),
        {
            let mut below = line(22.0);
            below.node.align_items = AlignItems::Start;
            below = below.kids([actions.kids([rows.button(Id::Leave, "Leave the room", 30.0)])]);
            if v.session.house.chat { below.kids([chat_box(v, rows, 698.0, 124.0)]) } else { below }
        },
    ]
}

fn pause(v: &View, rows: Rows) -> Vec<El> {
    let online = v.session.status == Status::Playing;
    let mut list = panel(520.0).kids([rows.button(Id::Resume, "Resume", 46.0)]);
    if !online {
        list = list.kids([rows.button(Id::Restart, "Restart", 46.0)]);
    }
    list = list.kids([
        rows.button(Id::OpenSettings, "Settings", 46.0),
        rows.button(Id::QuitToMenu, if online { "Leave the match" } else { "Quit to menu" }, 46.0),
    ]);
    let mut all = vec![heading(if online { "MENU" } else { "PAUSED" }), list];
    let others = v.session.room.iter().flat_map(|r| r.players.iter().filter(|p| p.id != r.you));
    if online && v.settings.voice && v.session.house.voice {
        all.push(
            panel(860.0)
                .kids(others.map(|p| {
                    let (id, tuned) = (Id::Person(p.id), v.voice.tuned(p.id));
                    let volume = if tuned.muted { "Muted".into() } else { percents(tuned.volume) };
                    rows.choice(id, &p.name, &volume)
                }))
                .kids([medium("How loud their voices are. Enter to mute.", 20.0, DIM).inset()]),
        );
    }
    if online {
        all.push(panel(520.0).kids([medium("The match keeps going", 24.0, CREAM)]));
    }
    all
}

// --------------------------------------------------------------- Settings

fn on_off(on: bool) -> &'static str {
    if on { "On" } else { "Off" }
}

fn settings(v: &View, rows: Rows) -> Vec<El> {
    let s = v.settings;
    let tabs = Tab::ALL.map(|tab| {
        let (id, open) = (Id::Tab(tab), v.menu.tab == tab);
        El::new(Node {
            padding: UiRect::axes(px(16), px(4)),
            border: UiRect::bottom(px(5)),
            ..default()
        })
        .fill(if rows.focused(id) { ACCENT } else { Color::NONE })
        .edge(if open { ACCENT } else { Color::NONE })
        .spot(Spot::Item(id))
        .kids([bold(tab.name(), 32.0, rows.ink(id, if open { CREAM } else { DIM }))])
    });
    let knob = |knob: Knob, label: &str| {
        rows.slider(Id::Knob(knob), label, knob.share(s), &knob.show(knob.get(s)))
    };
    let body = match v.menu.tab {
        Tab::Audio => vec![
            knob(Knob::Master, "Everything"),
            knob(Knob::Music, "Music"),
            knob(Knob::Engine, "Engine"),
            knob(Knob::Effects, "Hits and effects"),
            device(rows, Id::Speakers, "Play sound on", device_name(&v.voice.speakers, &s.speakers)),
        ],
        Tab::Voice => voice(v, rows, knob),
        Tab::Video => vec![
            rows.choice(Id::Fullscreen, "Full screen", on_off(s.fullscreen)),
            rows.choice(Id::Vsync, "Vsync (no tearing)", on_off(s.vsync)),
            rows.choice(Id::Motion, "Motion blur, shake and speed lines", &capital(s.effects.name())),
            rows.choice(Id::View, "Camera", s.view.name()),
            knob(Knob::Fov, "Field of view"),
            rows.choice(
                Id::Units,
                "Speed and distance",
                match s.units {
                    Units::Standard => "mph and miles",
                    Units::Metric => "km/h and km",
                },
            ),
        ],
        Tab::Controls => controls(v, rows, knob),
        Tab::Buttons => buttons(s.manual),
        Tab::Player => vec![
            rows.field(Id::Name, "Name", &s.player_name, "Player", 340.0),
            rows.field(Id::Plate, "License plate", &v.menu.plate, "", 240.0),
            rows.field(Id::Server, "Server address", &s.server, "", 560.0),
            rows.choice(Id::DriversTalk, "Captions: drivers", on_off(s.drivers_talk)),
            rows.choice(Id::Commentator, "Captions: commentator", on_off(s.commentator)),
        ],
    };
    let mut body = column(4.0).kids(body);
    // Every tab is as tall as the tallest, so the panel never jumps.
    body.node.min_height = px(480);
    vec![
        heading("SETTINGS"),
        panel(if v.menu.tab == Tab::Buttons { 1500.0 } else { 940.0 }).kids([
            line(6.0).kids(tabs),
            space(8.0),
            body,
            rows.button(Id::Back, "Back", 30.0),
        ]),
    ]
}

/// The name of a device, or what stands in for one.
fn device_name<'a>(devices: &'a [(String, String)], id: &str) -> &'a str {
    if id.is_empty() {
        return "System default";
    }
    devices.iter().find(|d| d.0 == id).map_or("Not plugged in", |d| &d.1)
}

/// Windows says "Speakers (2- Some USB Audio)": what it is, and then what it belongs to,
/// numbered if it was once in another socket. Many only differ in the second half.
fn device_parts(name: &str) -> (&str, Option<&str>) {
    let halves = name.strip_suffix(')').and_then(|n| n.split_once(" ("));
    let Some((what, of)) = halves.filter(|(what, of)| !what.trim().is_empty() && !of.trim().is_empty()) else {
        return (name, None);
    };
    let plain = of.split_once("- ").filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    (what.trim(), Some(plain.map_or(of, |(_, rest)| rest).trim()))
}

/// Leaves out the middle of what doesn't fit: both ends tell devices apart.
fn shorten(text: &str, most: usize) -> String {
    let all: Vec<char> = text.chars().collect();
    if all.len() <= most {
        return text.into();
    }
    let end = (most - 3) / 3;
    let start: String = all[..most - 3 - end].iter().collect();
    let rest: String = all[all.len() - end..].iter().collect();
    format!("{}...{}", start.trim_end(), rest.trim_start())
}

/// A row to pick a device: its whole name, on two lines if it has two parts.
fn device(rows: Rows, id: Id, label: &str, name: &str) -> El {
    let (what, of) = device_parts(name);
    // Smaller letters before leaving anything out.
    let size = match what.chars().count() {
        ..=30 if of.is_none() => 27.0,
        ..=34 => 23.0,
        _ => 20.0,
    };
    let mut value = column(0.0).kids([bold(shorten(what, 42), size, rows.ink(id, CREAM))]);
    value.node.align_items = AlignItems::Center;
    if let Some(of) = of {
        value = value.kids([medium(shorten(of, 46), 18.0, rows.ink(id, CREAM))]);
    }
    rows.wide_stepper(id, label, 470.0, [value])
}

fn voice(v: &View, rows: Rows, knob: impl Fn(Knob, &str) -> El) -> Vec<El> {
    let s = v.settings;
    let mut all = vec![rows.choice(Id::VoiceChat, "Voice chat", on_off(s.voice))];
    if !s.voice {
        all.push(
            medium("Hear the other players, and talk to them. Until then the microphone stays off.", 20.0, DIM)
                .inset(),
        );
        return all;
    }
    let listens = s.microphone == NO_MIC;
    let microphone =
        if listens { "None, just listen" } else { device_name(&v.voice.microphones, &s.microphone) };
    all.extend([
        knob(Knob::Voices, "The others"),
        device(rows, Id::Microphone, "Microphone", microphone),
    ]);
    if listens {
        return all;
    }
    all.extend([
        knob(Knob::Microphone, "Your volume"),
        rows.choice(Id::OpenMic, "Talk", if s.open_mic { "Just speak" } else { "Hold a button" }),
    ]);
    if s.open_mic {
        all.push(knob(Knob::Gate, "Ignore quieter than"));
    }
    let open = v.voice.is_open();
    let level = El::new(Node { width: px(300), height: px(16), ..default() }).fill(EMPTY).kids([
        El::new(Node { width: percent(0), height: percent(100), ..default() })
            .fill(if open { ACCENT } else { DIM })
            .spot(Spot::Live(Live::Voice)),
    ]);
    let mut meter = line(16.0).kids([
        medium("You sound like this", 27.0, CREAM),
        spring(),
        if open { talking(ACCENT) } else { El::new(default()) },
        level,
        space(0.0),
    ]);
    meter.node.height = px(54);
    // In line with the sliders.
    meter.node.padding = UiRect::new(px(16), px(146), px(0), px(0));
    all.push(meter);
    let help = v.voice.problem().unwrap_or_else(|| {
        if s.open_mic {
            "Set the bar above so that only your voice gets past it.".into()
        } else {
            "Hold V, the right stick of a gamepad, or R3 on the wheel to talk.".into()
        }
    });
    all.push(medium(help, 20.0, DIM).wrap(850.0).inset());
    all
}

/// What every button does, on each kind of controller.
fn buttons(manual: bool) -> Vec<El> {
    let (boost, lob) = if manual { ("R2", "L2") } else { ("Right paddle", "Left paddle") };
    let gears = if manual { "Paddles" } else { "" };
    let driving = [
        ["Driving", "Keyboard", "Gamepad", "Wheel"],
        ["Gas and brake", "W  S", "Triggers", "Pedals"],
        ["Steer", "A  D", "Left stick", "Wheel"],
        ["Handbrake", "Space", "A", "Clutch or square"],
        ["Boost", "Shift", "B", boost],
        ["Lob", "Ctrl", "X", lob],
        ["Gear down, up", "Q  E", "LB  RB", gears],
        ["Camera", "Tab", "Y", "Circle"],
        ["Look around", "Right mouse drag", "Right stick", "Arrow pad"],
        ["Horn", "F", "Left stick click", "Cross"],
        ["Police siren", "G", "D-pad up", "Triangle"],
    ];
    let rest = [
        ["On foot", "Keyboard", "Gamepad", "Wheel"],
        ["Get out, in or steal", "C", "D-pad down", "Arrow pad up"],
        ["Walk", "W A S D", "Left stick", "Pedals"],
        ["Look", "Mouse", "Right stick", "Arrow pad"],
        ["Run, jump", "Shift  Space", "B  A", "R2  Square"],
        ["Repair", "Hold E", "Hold X", "Hold cross"],
        ["", "", "", ""],
        ["Chat", "Enter or T", "", ""],
        ["Quick phrases", "1 to 6", "D-pad left, right", ""],
        ["Talk (voice chat)", "V", "Right stick click", "R3 or L3"],
        ["Play again", "R", "A", "Cross"],
        ["Menu", "Esc", "Menu", "Options"],
    ];
    let cell = |text: &str, width: f32, color: Color| {
        let mut cell = line(0.0).kids([medium(text, 20.0, color)]);
        cell.node.width = px(width);
        cell
    };
    let table = |rows: &[[&str; 4]]| {
        let rows = rows.iter().enumerate().map(|(i, [what, keys, pad, wheel])| {
            let (name, ink) = if i == 0 { (ACCENT, ACCENT) } else { (DIM, CREAM) };
            let mut row = line(0.0).kids([
                cell(what, 195.0, name),
                cell(keys, 180.0, ink),
                cell(pad, 175.0, ink),
                cell(wheel, 170.0, ink),
            ]);
            row.node.min_height = px(29);
            row
        });
        let mut table = El::new(Node { flex_direction: FlexDirection::Column, ..default() }).kids(rows);
        table.node.width = px(720);
        table
    };
    let mut list = vec![line(16.0).kids([table(&driving), table(&rest)]).inset()];
    // Side by side, starting at the same height.
    list[0].node.align_items = AlignItems::FlexStart;
    list.push(space(6.0));
    list.push(
        medium(
            "Playing alone: N new traffic   T amount of traffic   M mode   V course   X car   B bot",
            20.0,
            DIM,
        )
        .inset(),
    );
    list.push(medium("H shows the controls while driving", 20.0, DIM).inset());
    list
}

fn controls(v: &View, rows: Rows, knob: impl Fn(Knob, &str) -> El) -> Vec<El> {
    let limit = wheel::limiter::MAX_FORCE * 100.0;
    let wheel = match (&v.wheel.device, &v.wheel.error) {
        (Some(name), None) if v.wheel.force_feedback => format!("{name}, with force feedback"),
        (Some(name), None) => format!("{name}, without force feedback"),
        (Some(name), Some(e)) => format!("{name}. {e}"),
        (None, Some(e)) => format!("{e}. The keyboard works."),
        (None, None) if v.pad.is_some() => String::new(),
        (None, None) => "No wheel or gamepad found. The keyboard works.".into(),
    };
    let wheel = match v.pad {
        Some(pad) if wheel.is_empty() => pad.into(),
        Some(pad) => format!("{wheel}. Also {pad}"),
        None => wheel,
    };
    let bar = |width: f32, kids: Vec<El>| {
        El::new(Node { width: px(width), height: px(16), ..default() }).fill(EMPTY).kids(kids)
    };
    let filling = |live: Live| {
        El::new(Node { width: percent(0), height: percent(100), ..default() })
            .fill(ACCENT)
            .spot(Spot::Live(live))
    };
    let steering = bar(
        330.0,
        vec![
            El::new(Node {
                position_type: PositionType::Absolute,
                left: percent(50),
                margin: UiRect::left(px(-1)),
                width: px(2),
                height: percent(100),
                ..default()
            })
            .fill(DIM),
            El::new(Node {
                position_type: PositionType::Absolute,
                left: percent(50),
                top: px(-6),
                margin: UiRect::left(px(-7)),
                width: px(14),
                height: px(28),
                ..default()
            })
            .fill(ACCENT)
            .spot(Spot::Live(Live::Steer)),
        ],
    );
    let label = |t: &str| medium(t, 20.0, CREAM);
    let mut live = column(12.0).fill(INK.with_alpha(0.6)).kids([
        line(12.0).kids([
            label("Steering"),
            steering,
            space(0.0),
            label("Gas"),
            bar(130.0, vec![filling(Live::Gas)]),
            space(0.0),
            label("Brake"),
            bar(130.0, vec![filling(Live::Brake)]),
        ]),
        medium("", 20.0, CREAM).spot(Spot::Live(Live::Buttons)),
        medium(wheel, 20.0, DIM).wrap(850.0),
    ]);
    live.node.padding = UiRect::axes(px(16), px(12));
    vec![
        knob(Knob::WheelStrength, "Wheel strength"),
        medium(
            format!("A full bar is {limit:.0}% of the motor's power. The game never goes above that."),
            20.0,
            DIM,
        )
        .inset(),
        knob(Knob::WheelRange, "Turn for full steering"),
        knob(Knob::Vibration, "Controller vibration"),
        rows.choice(Id::SwapPedals, "Swap gas and brake", on_off(v.settings.swap_pedals)),
        rows.choice(Id::Manual, "Gearbox", if v.settings.manual { "Manual" } else { "Automatic" }),
        rows.choice(Id::SteeringHelp, "Steering help in slides", on_off(v.settings.steering_help)),
        space(4.0),
        live,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::Board;

    #[test]
    fn devices_keep_what_tells_them_apart() {
        for (name, parts) in [
            ("Speakers (Acme USB Audio)", ("Speakers", Some("Acme USB Audio"))),
            ("Headset Microphone (5- Acme Pro Wireless Chat)", ("Headset Microphone", Some("Acme Pro Wireless Chat"))),
            ("Digital Output (Acme(R) Audio)", ("Digital Output", Some("Acme(R) Audio"))),
            ("Line (Hi- Fi)", ("Line", Some("Hi- Fi"))),
            ("MacBook Pro Speakers", ("MacBook Pro Speakers", None)),
            ("Odd ()", ("Odd ()", None)),
            (" (Odd)", (" (Odd)", None)),
            ("", ("", None)),
        ] {
            assert_eq!(device_parts(name), parts, "{name:?}");
        }
        assert_eq!(shorten("Speakers", 20), "Speakers");
        let long = shorten("Ünited Loudspeaker Company Model 5000 Input 2", 30);
        assert!(long.starts_with("Ünited Loudspeaker") && long.ends_with("Input 2"), "{long}");
        assert!(long.chars().count() <= 30);
    }
    use crate::net::PlayerResult;

    fn player(id: u8, result: Option<(f32, f32, bool)>) -> Player {
        Player {
            id,
            name: format!("P{id}"),
            color: id,
            car: default(),
            driver: default(),
            plate: default(),
            wear: default(),
            ready: true,
            connected: true,
            result: result.map(|(time, score, holed)| PlayerResult {
                time,
                strokes: 0,
                style_strokes: 0,
                score,
                holed,
            }),
        }
    }

    fn order(players: &[Player], mode: Mode) -> Vec<u8> {
        ranking(players, mode).iter().map(|p| p.id).collect()
    }

    #[test]
    fn golf_ranks_by_score_and_race_by_time() {
        let players = [
            player(0, Some((60.0, 110.0, true))),
            player(1, Some((80.0, 95.0, true))),
            player(2, Some((70.0, 95.0, true))),
        ];
        // Equal scores go to the faster player.
        assert_eq!(order(&players, Mode::Golf), [2, 1, 0]);
        assert_eq!(order(&players, Mode::Race), [0, 2, 1]);
    }

    #[test]
    fn unfinished_players_come_last_whatever_their_numbers() {
        let players = [
            player(0, None),
            player(1, Some((10.0, 10.0, false))),
            player(2, Some((f32::NAN, f32::NAN, true))),
            player(3, Some((90.0, 120.0, true))),
        ];
        for mode in [Mode::Golf, Mode::Race] {
            assert_eq!(order(&players, mode), [3, 2, 1, 0]);
        }
    }

    #[test]
    fn car_bars_run_from_the_lowest_car_to_the_highest() {
        for (name, strength) in STRENGTHS {
            let all = CarKind::ALL.map(|c| standing(c, strength));
            assert!(all.iter().all(|v| (0.0..=1.0).contains(v)), "{name}");
            assert!(all.contains(&0.0) && all.contains(&1.0), "{name}");
        }
        assert_eq!(standing(CarKind::GolfCart, |s| s.top_speed), 0.0);
        assert_eq!(standing(CarKind::Bus, |s| s.power), 1.0);
        // The bus's weight still leaves room to tell the lighter cars apart.
        assert!(standing(CarKind::Coupe, |s| s.mass.ln()) > 0.2);
    }

    /// Everything written on a page.
    fn text(page: Page, menu: &Menu, session: &Session) -> String {
        let (settings, wheel) = (Settings::default(), Telemetry::default());
        let voice = Voice::default();
        let v = View { page, menu, settings: &settings, session, voice: &voice, draft: "", wheel: &wheel, pad: None };
        build(&v).all_text()
    }

    #[test]
    fn the_list_of_lobbies_says_what_is_going_on() {
        let menu = Menu::new(false, true);
        let mut session = Session::default();
        assert!(text(Page::Door, &menu, &session).contains("Looking for lobbies"));
        session.listing.find = Find::Offline("Can't reach the server.".into());
        assert!(text(Page::Door, &menu, &session).contains("Can't reach the server."));
        session.listing.find = Find::Online;
        assert!(text(Page::Door, &menu, &session).contains("Nobody has a lobby yet"));
        assert!(text(Page::Door, &menu, &session).contains("The server is full right now"));
        session.listing.max_players = 40;
        assert!(text(Page::Door, &menu, &session).contains("No new lobbies on this server|"));
        let lobby = |i: usize| protocol::Lobby {
            code: format!("AAAA{i}"),
            name: format!("Lobby {i}"),
            mode: protocol::Mode::Race,
            road: 0,
            players: i as u8 % 5,
            seats: if i == 3 { 3 } else { 4 },
            playing: i == 6,
            locked: false,
            permanent: false,
        };
        session.listing.lobbies = (0..9).map(lobby).collect();
        (session.listing.more, session.listing.may_create) = (4, true);
        let all = text(Page::Door, &menu, &session);
        for part in ["Lobby 0|", "Lobby 6|", "4/4|", "3/3|", "Full|", "Empty|", "Playing|", "1 to 7 of 13|"] {
            assert!(all.contains(part), "{part} in {all}");
        }
        assert!(!all.contains("Lobby 7") && !all.contains("No new lobbies") && all.contains("0 of 40 players"));
    }

    #[test]
    fn a_locked_server_shows_its_name_and_asks_for_the_password() {
        let mut menu = Menu::new(false, true);
        let mut session = Session::default();
        session.listing.find = Find::Online;
        session.listing.gate = Gate::Locked;
        session.listing.house.name = "Club house".into();
        let all = text(Page::Door, &menu, &session);
        assert!(all.contains("Club house|") && all.contains("needs a password") && all.contains("Password|"), "{all}");
        for part in ["Open a lobby", "Room code", "Nobody has a lobby", "players"] {
            assert!(!all.contains(part), "{part} in {all}");
        }
        menu.password = "secret".into();
        for (gate, words) in [(Gate::Wrong, "not the password"), (Gate::TooMany, "Too many wrong")] {
            session.listing.gate = gate;
            let all = text(Page::Door, &menu, &session);
            assert!(all.contains(words) && all.contains("******|") && !all.contains("secret"), "{all}");
        }
    }

    #[test]
    fn what_the_server_does_not_allow_is_not_offered() {
        let mut menu = Menu::new(false, true);
        menu.password = "x".into();
        let room = Room {
            code: "ABCD".into(),
            you: 0,
            host: 0,
            setup: default(),
            players: vec![player(0, None), player(1, None)],
            hear: default(),
            name: "Here".into(),
            locked: false,
            seats: 2,
        };
        let mut session = Session { room: Some(room), ..default() };
        let items = |session: &Session, page: Page| {
            let (settings, wheel) = (Settings { voice: true, ..default() }, Telemetry::default());
            let voice = Voice::default();
            let v = View { page, menu: &menu, settings: &settings, session, voice: &voice, draft: "", wheel: &wheel, pad: None };
            let mut all = Vec::new();
            build(&v).items(&mut all);
            all
        };
        let limited = [Id::Mode, Id::Road, Id::Hear, Id::Say, Id::Person(1)];
        let all = items(&session, Page::Room);
        assert!(limited.iter().all(|i| all.contains(i)));
        assert!(text(Page::Room, &menu, &session).contains("2 of 2 players"));
        assert!(items(&session, Page::NewLobby).contains(&Id::Password));
        let house = protocol::House { voice: false, chat: false, passwords: false, modes: 1, courses: 2, welcome: "Tea at four".into(), ..default() };
        session.listing.house = house.clone();
        session.house = house;
        let all = items(&session, Page::Room);
        assert!(!limited.iter().any(|i| all.contains(i)) && all.contains(&Id::Density));
        assert!(!items(&session, Page::Results).contains(&Id::Say));
        assert!(!items(&session, Page::NewLobby).contains(&Id::Password));
        let words = text(Page::Room, &menu, &session);
        assert!(words.contains("Off here|") && words.contains("Tea at four|"));
    }

    #[test]
    fn passwords_are_not_shown() {
        let mut menu = Menu::new(false, true);
        menu.password = "ü secret".into();
        menu.board = Some(Board { field: Id::Password, next: Id::Unlock, capitals: false });
        for page in [Page::Locked, Page::NewLobby, Page::Board] {
            let all = text(page, &menu, &Session::default());
            assert!(all.contains("********|") && !all.contains("secret"), "{all}");
        }
    }

    #[test]
    fn race_results_never_mention_strokes() {
        let mut room = Room {
            code: "ABCD".into(),
            you: 0,
            host: 0,
            setup: MatchSetup { mode: Mode::Race, ..default() },
            players: vec![player(0, Some((60.0, 60.0, true))), player(1, None)],
            hear: default(),
            name: "Here".into(),
            locked: false,
            seats: 4,
        };
        let text = |room: &Room| {
            let session = Session { room: Some(room.clone()), ..default() };
            text(Page::Results, &Menu::new(false, true), &session).to_lowercase()
        };
        assert!(!text(&room).contains("stroke") && text(&room).contains("60.0"));
        room.setup.mode = Mode::Golf;
        assert!(text(&room).contains("strokes"));
    }

    #[test]
    fn host_waits_for_everyone_still_connected() {
        let mut room = Room {
            code: "ABCD".into(),
            you: 0,
            host: 0,
            setup: default(),
            players: vec![player(0, None), player(1, None)],
            hear: default(),
            name: "Here".into(),
            locked: false,
            seats: 4,
        };
        room.players[0].ready = false;
        assert!(can_start(&room));
        room.players[1].ready = false;
        assert!(!can_start(&room));
        room.players[1].connected = false;
        assert!(can_start(&room));
    }
}
