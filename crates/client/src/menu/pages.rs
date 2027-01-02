//! What each menu looks like. Pure: state in, description out.

use bevy::prelude::*;
use identity::{boards::Shown, friends::Code};
use protocol::{Class, Gate, Row, Signal};
use sim::{CarKind, CarSpec, Help, Mode};
use wheel::Telemetry;

use super::{
    BOARD_ROWS, FRIEND_ROWS, Id, Knob, LIST_ROWS, Menu, Page, Tab, events, goods, lobby_id, party, dial, tuning,
    ui::{El, INK, Live, Rows, Spot, bold, column, dot, line, medium, panel, signal_icon, space, spring, talking, typed},
};
use crate::{
    NO_TRAFFIC, SPACINGS,
    binds::{Action, Names},
    boards::{Boards, few},
    card,
    daily::{BONUS, next_in},
    emotes::PLACES,
    friends::{Entry, Friends, Contact, Group, book::Bond},
    chat,
    hud::{ACCENT, CREAM, DIM, EMPTY, PANEL, PINK},
    finale::thousands,
    flyover, preview, shop,
    input::Device,
    lot::casino::table,
    net::{Find, Player, Room, Session, Status},
    people::{Slot, cast, stage},
    prompts::{Look, Way, key, mark},
    voice::{NO_MIC, Voice},
    results,
    update::{Step, Updates},
    settings::{MatchSetup, PLAYER_COLORS, Settings, Trouble, Units},
};

pub struct View<'a> {
    pub page: Page,
    pub menu: &'a Menu,
    pub settings: &'a Settings,
    pub session: &'a Session,
    pub boards: &'a Boards,
    pub friends: &'a Friends,
    pub updates: &'a Updates,
    /// Somebody else's round is on.
    pub watching: bool,
    /// In front of the mall or at the casino.
    pub meets: bool,
    /// On a motorcycle, in the middle of a round.
    pub rides: bool,
    /// Why they can't have another car there right now.
    pub keeps: Option<&'static str>,
    /// What there is to say at the end of a round played alone.
    pub sheet: Option<&'a results::Sheet>,
    /// The same for a run of Cut Up.
    pub run: Option<&'a crate::highway::Report>,
    pub voice: &'a Voice,
    /// What is being typed for the others to read.
    pub draft: &'a str,
    /// The last line of the chat that shows is the one before this.
    pub read: usize,
    pub wheel: &'a Telemetry,
    /// The gamepad, if there is one.
    pub pad: Option<&'a str>,
    pub names: Names<'a>,
}

impl View<'_> {
    /// The room that the page is about. None where a round alone is set up.
    pub fn room(&self) -> Option<&Room> {
        self.session.room.as_ref()
    }
}

pub fn build(v: &View) -> El {
    let rows = Rows(v.menu.focus, v.menu.after());
    // Everywhere else on the screen than the other pages, and the film can be seen behind it.
    if v.page == Page::Finish {
        let run = || v.run.map(|r| crate::highway::card(r, v.menu.focus));
        return v.sheet.map(|s| results::card(s, v.menu.focus)).or_else(run).unwrap_or(El::new(default()));
    }
    let content = match v.page {
        Page::Main => main_menu(v, rows),
        Page::Setup => setup(v, rows),
        Page::Today => today(v, rows),
        Page::Driver if let Some(it) = &v.menu.mixing && let dial::Of::Cloth(slot, which) = it.of => dial::cloth(v, rows, it, slot, which),
        Page::Driver => driver(v.settings, v.menu.before, rows, &v.names.confirm()),
        Page::Emotes => emotes(v, rows),
        Page::Tuning => tuning::page(v, rows),
        Page::Shop => goods::page(v, rows),
        Page::Records => records(v, rows),
        Page::Hello => hello(v, rows),
        Page::Door => door(v, rows),
        Page::Host => host(v, rows),
        Page::Welcome => first_server(rows),
        Page::NewLobby => new_lobby(v, rows),
        Page::Locked => locked(v, rows),
        Page::Board => board(v, rows),
        Page::Connecting => connecting(v, rows),
        Page::Room => v.session.room.as_ref().map_or(vec![], |r| room(v, r, rows)),
        Page::Results => v.session.played().map_or(vec![], |r| if r.is_ceremony() { party::ceremony(v, r, rows) } else { results(v, r, rows) }),
        Page::Between => v.room().map_or(vec![], |r| party::page(v, r, rows)),
        Page::Events => events::page(v, rows),
        Page::Rules => events::rules(v, rows),
        Page::Settings => settings(v, rows),
        Page::Pause => pause(v, rows),
        Page::Finish => vec![],
        Page::Friends => friends(v, rows),
        Page::Person => person(v, rows),
        Page::AddFriend => add_friend(v, rows),
        Page::Blocked => blocked(v, rows),
        Page::Report => report(v, rows),
        Page::Update => update(v, rows),
    };
    let hint = if v.wheel.device.is_some() {
        {
            let names = Names { device: Device::Wheel, ..v.names };
            let own = |look, name| mark(look, name);
            format!(
                "{} {} {} {}      Wheel: {} {} to move, {} {} to change, {} to choose, {} to go back",
                own(Look::Mouse, "Mouse"), own(Look::Arrows, "Arrow keys"), key("Enter"), key("Esc"),
                // Every wheel has these. Dials and paddles do the same where there are any.
                own(Look::DPad(Way::Up), "Arrow pad up"), own(Look::DPad(Way::Down), "Arrow pad down"),
                own(Look::DPad(Way::Left), "Arrow pad left"), own(Look::DPad(Way::Right), "Arrow pad right"), names.confirm(), names.back(),
            )
        }
    } else if v.pad.is_some() {
        let names = Names { device: Device::Gamepad, ..v.names };
        let (choose, back) = (names.confirm(), names.back());
        format!("{} {} {} to move      {} {choose} to choose      {} {back} to go back", mark(Look::Mouse, "Mouse"), mark(Look::Arrows, "Arrow keys"), mark(Look::Stick, "Left stick"), key("Enter"), key("Esc"))
    } else {
        format!("{} {} to move      {} to choose      {} to go back", mark(Look::Mouse, "Mouse"), mark(Look::Arrows, "Arrow keys"), key("Enter"), key("Esc"))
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
    .fill(if v.page == Page::Pause || v.menu.pauses() { PANEL.with_alpha(0.45) } else { Color::NONE })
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

pub fn heading(text: &str) -> El {
    bold(text, 88.0, CREAM).shadow(5.0)
}

fn main_menu(v: &View, rows: Rows) -> Vec<El> {
    vec![
        El { logo: true, ..El::new(crate::logo::node()) },
        panel(470.0).kids([rows.button(Id::Solo, "Play solo", 41.0)]).kids(v.menu.dailies.then(|| today_button(v, rows))).kids([
            rows.button(Id::Multiplayer, "Multiplayer", 41.0),
            friends_button(v, rows, 41.0),
            rows.button(Id::OpenBoards, "Leaderboards", 41.0),
            rows.button(Id::OpenDriver, "Driver", 41.0),
            shop_button(v, rows, 41.0),
            rows.button(Id::OpenSettings, "Settings", 41.0),
            rows.button(Id::Quit, "Quit", 41.0),
        ])
        .kids(v.updates.short().map(|text| rows.button(Id::OpenUpdate, &text, 25.0))),
    ]
    .into_iter()
    .chain(trouble(v.settings).map(|text| {
        // Below the name of the game, where nothing else is.
        let mut el = panel(560.0).edge(PINK).kids([medium(text, 24.0, CREAM).wrap(510.0)]);
        (el.node.position_type, el.node.right, el.node.bottom) = (PositionType::Absolute, px(28), px(110));
        el
    }))
    .collect()
}

/// What was wrong with the settings file, and what became of it.
fn trouble(settings: &Settings) -> Option<String> {
    Some(match settings.trouble.as_ref()? {
        Trouble::Kept(name) => format!("Your settings file could not be read, or not all of it. The old one is kept next to the new one, as {name}."),
        Trouble::Changed(name) => format!("Your points or what you own were changed outside the game. They are back to how the game last saved them. The changed file is kept as {name}."),
        Trouble::Locked => "Your settings file could not be read. It stays as it is, and nothing new is saved this time. Quit and start again to get everything back.".into(),
    })
}

/// Leads to the drive of the day, and says which it is. Nothing about it is ever missed, so it only says what is done.
fn today_button(v: &View, rows: Rows) -> El {
    let id = Id::Today;
    let d = v.menu.today;
    let dim = rows.ink(id, DIM);
    rows.row(id, 82.0)
        .kids([column(0.0).kids([bold("Today's drive", 41.0, rows.ink(id, CREAM)), medium(d.card.name, 20.0, dim)]), spring()])
        .kids(v.settings.daily.best(d.day).map(|_| medium("done", 24.0, dim)))
}

/// Leads to the shop, and says if something was earned that nobody has looked at yet.
fn shop_button(v: &View, rows: Rows, size: f32) -> El {
    let button = rows.button(Id::Shop, "Shop", size);
    if v.settings.fresh.is_empty() { button } else { button.kids([goods::new(rows.focused(Id::Shop))]) }
}

/// What a course is called. Two of them are only for one mode, and have its name.
pub fn road_name(road: sim::Road, mode: protocol::Mode) -> &'static str {
    match road {
        sim::Road::CutUp | sim::Road::Downhill if mode != protocol::Mode::Getaway => mode_name(road, mode),
        _ => road.name(),
    }
}

/// The same while it is played.
pub fn world_name(w: &sim::World) -> &'static str {
    road_name(w.road, if w.chase.is_some() { protocol::Mode::Getaway } else { w.mode.into() })
}

/// Cut Up is a mode for whoever plays it, and a road in the rules.
pub fn mode_name(road: sim::Road, mode: protocol::Mode) -> &'static str {
    match mode {
        _ if road == sim::Road::PuttPalace => "Mini Golf",
        _ if road == sim::Road::CutUp && mode != protocol::Mode::Getaway => "Cut Up",
        _ if road == sim::Road::Downhill => "Downhill",
        _ if road.is_meet() => "Car Meet",
        protocol::Mode::Golf => "Golf",
        protocol::Mode::Race => "Race",
        protocol::Mode::Getaway => "Getaway",
    }
}

/// Without a full stop at its end, like every line under a row.
pub fn mode_rule(setup: &MatchSetup) -> &'static str {
    match setup.mode {
        _ if setup.is_party() => "Five short events with points. Whoever is last picks a silly rule for the next one",
        _ if setup.is_putt() => "At most ten strokes a hole, and 90 to 150 seconds",
        _ if setup.is_cut_up() => "Weave through traffic as fast as you dare. One bad crash ends the run",
        _ if setup.road == sim::Road::Casino => "Park, walk in and play blackjack, poker or the slots. It is only ever style points",
        _ if setup.is_meet() => "Nothing to win. Show your car, turn circles, talk. Friends can join at any time",
        _ if setup.is_downhill() => "Four rounds, no engines. Getting down pays, getting down first pays more",
        _ if setup.is_getaway() => "One robber, and everybody else is the police. Take turns. Most points wins",
        Mode::Golf => "Get the ball in the hole. Every hit adds 5 seconds",
        Mode::Race if setup.road == sim::Road::ShortGame => "No ball. Three laps over the jumps, and the first one over the line wins",
        Mode::Race if setup.road == sim::Road::DivotDowns => "No ball. Three laps, and the first one over the line wins",
        Mode::Race if setup.road == sim::Road::BunkerHill => "No ball, and dirt bikes only. Two laps, and the first one over the line wins",
        Mode::Race => "No ball. First car to the end of the road wins",
    }
}

/// How often one goes round a dirt track.
pub fn laps(road: sim::Road) -> String {
    capital(crate::dirt::many(road))
}

pub fn on_off(on: bool) -> &'static str {
    if on { "On" } else { "Off" }
}

/// A lobby can play without it, and then it is no fault that there is none.
fn aim_line(v: &View) -> &'static str {
    let without = v.room().is_some_and(|r| r.setup.mode == sim::Mode::Golf && !r.setup.aim_line);
    if v.settings.aim_line && without { "On, but not in this lobby" } else { on_off(v.settings.aim_line) }
}

pub fn hill_rounds() -> String {
    format!("{}, and the last one counts double", protocol::HILL_ROUNDS)
}

pub fn rolls_name(setup: &MatchSetup) -> &'static str {
    if setup.mode == Mode::Golf { "Rolls along" } else { "Stays at home" }
}

pub fn carts_name(setup: &MatchSetup) -> &'static str {
    if setup.carts { "Golf carts" } else { "Any car" }
}

pub fn density_name(setup: &MatchSetup) -> &'static str {
    match SPACINGS.get(setup.density).map(|s| s.1) {
        Some("light") => "Light",
        Some("medium") => "Medium",
        Some("heavy") => "Heavy",
        Some("none") => "None",
        _ => "Unknown",
    }
}

/// The film of the course, with a map of it in the corner.
pub fn course_picture(setup: &MatchSetup, height: f32, waits: bool) -> El {
    let share = height / flyover::SIZE.1;
    if setup.is_party() {
        let mut el = party::collage(flyover::SIZE.0 * share, height);
        el.node.align_self = AlignSelf::Center;
        return el;
    }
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
    let mut note = El::new(Node {
        position_type: PositionType::Absolute,
        left: px(10),
        bottom: px(10),
        padding: UiRect::axes(px(12), px(4)),
        ..default()
    });
    note = note.fill(PANEL).kids([medium("Laying out the course", 18.0, CREAM)]);
    let mut el = El::new(Node {
        width: px(flyover::SIZE.0 * share),
        height: px(height),
        flex_shrink: 0.0,
        align_self: AlignSelf::Center,
        ..default()
    });
    el.film = true;
    // A road without an end has no place on a map.
    el.kids((!setup.is_cut_up() && !setup.is_meet()).then_some(map)).kids(waits.then_some(note))
}

/// What the course is like, in one line.
fn course_facts(setup: &MatchSetup, units: Units) -> String {
    let length = units.course(if setup.road == sim::Road::ShortGame { 3.0 * sim::dirt::AROUND } else { sim::COURSE_LENGTH });
    let blurb = if setup.is_getaway() && setup.road == sim::Road::CutUp { "Six lanes, all one way, closed at both ends" } else { setup.road.blurb() };
    match setup.mode {
        _ if setup.is_putt() => format!("{blurb}.  Par {}", setup.road.par()),
        _ if setup.is_cut_up() || setup.is_meet() => blurb.into(),
        _ if setup.is_downhill() => format!("{blurb}.  {length}"),
        Mode::Golf => format!("{blurb}.  Par {}, {length}", setup.road.par()),
        Mode::Race => format!("{blurb}.  {length}"),
    }
}

pub fn pattern(v: &View) -> &'static str {
    if v.settings.same_traffic { "Keep the last one" } else { "New every round" }
}

/// Which traffic it is. On an empty road there is nothing to choose, and it must not sound as if there were.
pub fn each_round(rows: Rows, setup: &MatchSetup, value: &str) -> El {
    const LABEL: &str = "Traffic pattern";
    if setup.density == NO_TRAFFIC { among(LABEL, "Empty road".into()) } else { rows.choice(Id::Pattern, LABEL, value) }
}

/// Rows that take up less room, where there are many.
pub fn low(mut row: El) -> El {
    row.node.height = px(34);
    row
}

/// How the round is played, apart from what and where. Another rule is one more row.
pub fn house_rules(rules: impl IntoIterator<Item = El>) -> El {
    rules_box("House rules", rules)
}

fn rules_box(caption: &str, rules: impl IntoIterator<Item = El>) -> El {
    let mut all = column(0.0).kids([medium(caption, 18.0, DIM).inset()]).kids(rules.into_iter().map(low));
    all.node.padding = UiRect::vertical(px(4));
    all.node.flex_shrink = 0.0;
    all.fill(EMPTY.with_alpha(0.45))
}

fn setup(v: &View, rows: Rows) -> Vec<El> {
    let s = &v.settings.solo;
    // As many as there is room for, whatever was chosen for something bigger.
    let clock = v.settings.against_clock();
    let rivals = protocol::Bots { count: v.settings.rivals.count.max(u8::from(!clock)).min(s.seats() - 1), ..v.settings.rivals };
    let round = panel(780.0).kids([
        course_picture(s, flyover::SIZE.1, v.menu.laying_out),
        if s.is_cut_up() || s.is_downhill() || s.is_putt() { among("Course", road_name(s.road, s.kind()).into()) } else if s.is_meet() { rows.choice(Id::Road, "Place", s.road.name()) } else { rows.choice(Id::Road, "Course", s.road.name()) },
        medium(course_facts(s, v.settings.units), 20.0, DIM).inset(),
    ])
    .kids([rows.choice(Id::Mode, "Mode", mode_name(s.road, s.kind()))])
    // At a meet the line about the place says it already.
    .kids((!s.is_meet()).then(|| medium(if clock { "One run against the clock, without an engine" } else { mode_rule(s) }, 20.0, DIM).inset()));
    // The road is the same wherever it begins, so this is no rule.
    let round = round.kids(s.is_on_highway().then(|| rows.choice(Id::Begins, if s.chase { "Scenery" } else { "Begins in" }, crate::highway::scenery_name(s.begins))));
    // No traffic on the putting course, and no race.
    let mut round = round.kids([if s.is_cut_up() {
        what_pays()
    } else if s.is_meet() {
        house_rules([rows.choice(Id::Weather, "Weather", s.weather.name())])
    } else if s.is_getaway() {
        house_rules([
            rows.choice(Id::Bots, "Others", &bots(rivals)),
            rows.choice(Id::Density, "Traffic", density_name(s)),
            rows.choice(Id::Weather, "Weather", s.weather.name()),
            low(among("You start as", "The robber".into())),
        ])
    } else if clock {
        house_rules([rows.choice(Id::Bots, "Others", &bots(rivals)), among("Rounds", "1".into())])
    } else if s.is_downhill() {
        house_rules([
            rows.choice(Id::Bots, "Others", &bots(rivals)),
            rows.choice(Id::Rolls, "Golf ball", rolls_name(s)),
            among("Rounds", hill_rounds()),
        ])
    } else if s.is_putt() {
        house_rules([
            rows.choice(Id::Carts, "Cars", carts_name(s)),
            rows.choice(Id::Harm, "Damage", s.harm.name()),
            rows.choice(Id::Weather, "Weather", s.weather.name()),
        ])
    } else if s.road.is_dirt() {
        house_rules([
            rows.choice(Id::Bots, "Others", &bots(rivals)),
            s.road.route().map_or_else(|| among("Laps", laps(s.road)), |way| rows.choice(Id::Route, "Route", way)),
            rows.choice(Id::Harm, "Damage", s.harm.name()),
            rows.choice(Id::Weather, "Weather", s.weather.name()),
        ])
    } else {
        house_rules([
            rows.choice(Id::Density, "Traffic", density_name(s)),
            each_round(rows, s, if v.settings.weekly { "Weekly leaderboard" } else { pattern(v) }),
            rows.choice(Id::Harm, "Damage", s.harm.name()),
            rows.choice(Id::Weather, "Weather", s.weather.name()),
        ])
    }]);
    // As high in every mode, so that nothing moves when one is chosen.
    round.node.min_height = px(668);
    // Before the start, so nobody drives their best round for nothing.
    let (word, ink) = match v.boards.verdict(v.settings, v.menu.bot) {
        _ if v.menu.broke => ("Something went wrong, so this ended early. Sorry! You can start again".into(), PINK),
        _ if s.road == sim::Road::Casino => ("The dealer has time for you. In a lobby friends can join".into(), ACCENT),
        _ if s.is_meet() => ("Alone it is for looking around. In a lobby your friends come too".into(), ACCENT),
        verdict if s.is_cut_up() => (format!("{}. {}", cut_up_best(v.settings.cut_up_best), verdict.unwrap_or_else(|no| no)), ACCENT),
        _ if s.is_downhill() && !clock => ("What you roll down in is drawn, and changes every round".into(), ACCENT),
        _ if s.road.is_dirt() => ("Just for fun: there is no leaderboard for this track".into(), CREAM),
        _ if s.is_getaway() => ("Your getaway car. The police bring their own".into(), ACCENT),
        Ok(yes) => (yes.into(), ACCENT),
        Err(no) => (no.into(), CREAM),
    };
    let car = panel(620.0).kids((!s.is_downhill() || clock).then(|| car_picker(v, rows, preview::SIZE.1, true)).into_iter().flatten()).kids([
        spring(),
        medium(word, 20.0, ink).wrap(560.0).inset(),
        rows.button(Id::Start, "Start", 46.0),
        rows.button(Id::Events, "All events", 30.0),
        rows.button(Id::Back, "Back", 30.0),
    ]);
    let mut both = line(22.0).kids([round, car]);
    // Without a car to choose there are only the buttons.
    both.node.align_items = if s.is_downhill() && !clock { AlignItems::FlexEnd } else { AlignItems::Stretch };
    vec![heading("PLAY SOLO"), both]
}

/// The drive of the day, where nothing can be changed.
fn today(v: &View, rows: Rows) -> Vec<El> {
    let (d, now) = (v.menu.today, v.boards.now());
    let s = &d.setup();
    let round = panel(780.0).kids([
        course_picture(s, 210.0, v.menu.laying_out),
        bold(d.card.name, 44.0, CREAM).inset(),
        medium(d.card.line, 22.0, CREAM).wrap(700.0).inset(),
        rules_box("The same for everybody", [
            fact("Course", d.road.name().into()),
            fact("Mode", mode_name(d.road, s.kind()).into()),
            fact("Traffic", density_name(s).into()),
            fact("Weather", s.weather.name().into()),
            fact("Damage", s.harm.name().into()),
        ]),
        medium(mode_rule(s), 20.0, DIM).inset(),
        medium(format!("The next one comes {}", next_in(now)), 20.0, DIM).inset(),
    ]);
    let done = v.settings.daily;
    let pays = match done.best(d.day) {
        _ if done.paid != d.day => Some(format!("The first finish today pays {BONUS:.0} style points")),
        Some(best) => Some(format!("Your best today: {:.1}", crate::bests::seconds(best))),
        None => None,
    };
    let (word, ink) = match v.boards.today(&d, v.settings, v.menu.bot) {
        Ok(yes) => (yes, ACCENT),
        Err(no) => (no, CREAM),
    };
    let car = d.card.car;
    let lent = (!v.settings.owns(car)).then(|| medium("Lent for the day. It goes back after", 18.0, DIM).inset());
    let side = panel(620.0)
        .kids([car_picture(130.0), fact("Car", car.spec().name.into())])
        .kids(lent)
        .kids(week_so_far(v))
        .kids(pays.map(|text| medium(text, 20.0, CREAM).inset()))
        .kids([
            spring(),
            medium(word, 20.0, ink).wrap(560.0).inset(),
            rows.button(Id::StartToday, "Start", 46.0),
        ])
        .kids((!v.settings.server.is_empty()).then(|| rows.button(Id::TodayBoard, "Leaderboard", 30.0)))
        .kids([rows.button(Id::Back, "Back", 30.0)]);
    let mut both = line(22.0).kids([round, side]);
    both.node.align_items = AlignItems::Stretch;
    vec![heading("TODAY'S DRIVE"), both]
}

/// The best few with the car of the day. None if nobody can tell, as the page says why already.
fn week_so_far(v: &View) -> Option<El> {
    let listing = v.boards.listing.as_ref();
    if v.settings.server.is_empty() || listing.is_none() && v.boards.problem.is_some() {
        return None;
    }
    let (d, friends) = (v.menu.today, v.friends.codes().into_iter().map(|c| Code(c).tag()).collect::<Vec<_>>());
    let blocked: Vec<_> = v.friends.blocked().iter().map(|e| e.code.tag()).collect();
    let row = |el: El| {
        let mut row = line(12.0).kids([el]);
        (row.node.height, row.node.padding) = (px(30), UiRect::axes(px(16), px(0)));
        row
    };
    let one = |r: &Row| {
        let ink = if r.you { ACCENT } else if friends.contains(&r.tag) { CREAM } else { DIM };
        let rank = El::new(Node { width: px(44), flex_shrink: 0.0, ..default() }).kids([bold(r.rank.to_string(), 20.0, ink)]);
        // The widest names there are take less.
        let name = El::new(Node { width: px(360), flex_shrink: 0.0, overflow: Overflow::clip(), ..default() }).kids([medium(shown_name(r), 20.0, ink)]);
        row(rank).kids([name, spring(), bold(format!("{:.2}", score(r, d.road, d.card.mode)), 20.0, ink)])
    };
    let all: Vec<El> = match listing.map(|l| few(l, &friends, &blocked)) {
        None => vec![row(medium("Looking...", 20.0, DIM))],
        Some(rows) if rows.is_empty() => vec![row(medium("Nobody yet. First place is free.", 20.0, DIM))],
        Some(rows) => rows.into_iter().map(one).collect(),
    };
    let mut list = column(0.0).kids([medium("This week, same course and car", 18.0, DIM).inset()]).kids(all);
    // As high as it gets, so that nothing moves when the answer comes.
    (list.node.height, list.node.flex_shrink) = (px(174), 0.0);
    Some(list.fill(EMPTY.with_alpha(0.45)))
}

/// How long Cut Up goes on in a lobby.
pub fn cut_up_time() -> String {
    format!("{} minutes", protocol::CUT_UP / sim::TICK_RATE / 60)
}

fn cut_up_best(best: u32) -> String {
    match best {
        0 => "No run yet. Every good one goes into your best score".into(),
        _ => format!("Your best run: {}", crate::finale::thousands(best)),
    }
}

/// In place of the house rules, as nothing can be changed about it.
fn what_pays() -> El {
    let mut all = column(0.0).kids([medium("What pays", 18.0, DIM).inset()]).kids([
        low(fact("Close passes", "The closer and faster, the more".into())),
        low(fact("Between two cars", "The most of all".into())),
        low(fact("One after the other", format!("Up to {} times the points", sim::cutup::MOST_TIMES))),
        low(fact("A light touch", "Back to single points".into())),
        low(fact("The third touch", "Back to zero. Your best run stays".into())),
    ]);
    all.node.padding = UiRect::vertical(px(4));
    all.node.flex_shrink = 0.0;
    all.fill(EMPTY.with_alpha(0.45))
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
    let wanted = match sim::Road::LEGENDARY.into_iter().find(|r| r.legend() == car) {
        _ if let Some(price) = shop::price(car) => match price.checked_sub(settings.style_points) {
            Some(more) if more > 0 => format!("{} style points. {} more to go", thousands(price), thousands(more)),
            _ => goods::pay(settings, v.menu.asking.is_some(), price),
        },
        Some(road) => format!("Some nights on {}. Steal it, then finish in it", road.name()),
        None => "Steal one from traffic and finish in it to keep it".into(),
    };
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
    // Nobody is in a hurry at a meet, where one shows the car.
    let compares = compare && !settings.solo.is_meet();
    let mut all = vec![
        // The gearbox takes some of its room.
        car_picture(if compares { height - 60.0 } else { height }),
        if v.menu.dealt.is_some() {
            among(sort(car), spec.name.into())
        } else {
            rows.choice(Id::Car, sort(car), &if locked { format!("{}  (locked)", spec.name) } else { spec.name.into() })
        },
    ];
    if v.menu.dealt.is_some() {
        let own = settings.car.spec().name;
        let rides = if car.is_bike() { "rides" } else { "drives" };
        let why = if settings.car == car { format!("Everybody {rides} one here") } else { format!("Everybody {rides} one here. Your {own} waits outside") };
        all.push(medium(why, 20.0, ACCENT).inset());
    }
    // The room has no space for more than what matters.
    if (compare || locked) && !v.menu.dealt.is_some() {
        all.push(medium(if locked { wanted } else { spec.blurb.into() }, 20.0, if locked { ACCENT } else { DIM }).inset());
    }
    all.push(low(gearbox(settings, rows)));
    all.push(low(tuning::way(v, rows)));
    if compares {
        all.push(bars);
    }
    all
}

/// Something that is so, and nobody can change here.
pub fn fact(label: &str, value: String) -> El {
    let mut el = line(16.0).kids([medium(label, 27.0, DIM), spring(), bold(value, 27.0, CREAM)]);
    el.node.padding = UiRect::axes(px(16), px(0));
    el.node.height = px(54);
    el
}

/// The same among rows with arrows: the value stands where theirs do, if there is room for it.
pub fn among(label: &str, value: String) -> El {
    let place = Node { min_width: px(190.0 + 2.0 * (44.0 + 16.0)), justify_content: JustifyContent::Center, ..default() };
    let mut el = line(16.0).kids([medium(label, 27.0, DIM), spring(), El::new(place).kids([bold(value, 27.0, CREAM)])]);
    el.node.padding = UiRect::axes(px(16), px(0));
    el.node.height = px(54);
    el
}

/// What the row is called in which one picks what to drive.
pub fn sort(kind: CarKind) -> &'static str {
    if kind.is_bike() { "Motorcycle" } else { "Car" }
}

/// Everyone picks their own, before every round.
fn gearbox(settings: &Settings, rows: Rows) -> El {
    rows.choice(Id::Manual, "Gearbox", if settings.manual { "Manual" } else { "Automatic" })
}

impl El {
    /// Lines small print up with the labels in the rows around it.
    pub fn inset(mut self) -> Self {
        self.node.margin = UiRect::left(px(16));
        self
    }
}

/// Pick somebody ready-made, or change them piece by piece.
fn driver(settings: &Settings, before: Option<crate::people::Character>, rows: Rows, confirm: &str) -> Vec<El> {
    let who = &settings.driver;
    let person = &cast::CAST[who.voice as usize];
    let own = cast::ready_made(who).is_none();
    let slots = Slot::ROWS.map(|slot| {
        let part = who.part(slot);
        let mut row = rows.choice(Id::Part(slot), slot.name(), part.name);
        row.node.height = px(41);
        row.node.width = auto();
        row.node.flex_grow = 1.0;
        let id = Id::Style(slot);
        let mut style = El::new(Node {
            width: px(128),
            height: px(41),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            flex_shrink: 0.0,
            ..default()
        });
        if let Some((name, _)) = who.style(slot) {
            style = style
                .fill(if rows.focused(id) { ACCENT } else { Color::NONE })
                .spot(Spot::Item(id))
                .kids([El::new(Node { width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() })
                    .spot(Spot::Arrow(id, 1))
                    .kids([medium(name, 21.0, rows.ink(id, CREAM))])]);
        }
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
                    .fill(print(who.paint(slot, i)));
                // The others open the page with all colors.
                let color = if slot.takes_dye() { color } else { color.spot(Spot::Arrow(id, 1)) };
                el = el
                    .fill(if rows.focused(id) { ACCENT } else { Color::NONE })
                    .spot(Spot::Item(id))
                    .kids([color]);
            }
            el
        });
        line(4.0).kids([row, style]).kids(swatches)
    });
    let name = if own { "Your own" } else { person.name };
    let clothes = panel(800.0)
        .kids([rows.choice(Id::Preset, "Driver", name)])
        .kids(slots)
        .kids([medium(format!("Left and right to change. {confirm} for prints and colors."), 18.0, DIM).inset()])
        .kids(before.map(|_| rows.button(Id::AsBefore, "Back to how I was", 30.0)));
    let mut portrait = portrait(settings);
    portrait = portrait.kids([
        spring(),
        rows.button(Id::OpenEmotes, "Emotes", 30.0),
        rows.button(Id::Randomize, "Surprise me", 30.0),
    ]);
    portrait = portrait.kids([rows.button(Id::Back, "Back", 30.0)]);
    let mut both = line(22.0).kids([clothes, portrait]);
    both.node.align_items = AlignItems::Stretch;
    vec![heading("DRIVER"), both]
}

/// What is where on the wheel of emotes. Whoever is on the stage shows what each of them is.
fn emotes(v: &View, rows: Rows) -> Vec<El> {
    const WHERE: [&str; PLACES] = ["Top", "Top right", "Right", "Bottom right", "Bottom", "Bottom left", "Left", "Top left"];
    let places = (0..PLACES).map(|i| {
        let label = format!("{}   {}", i + 1, WHERE[i]);
        rows.choice(Id::Emote(i), &label, v.settings.emotes[i].name(v.settings))
    });
    let device = if v.wheel.device.is_some() { Device::Wheel } else if v.pad.is_some() { Device::Gamepad } else { Device::Keyboard };
    let button = Names { device, ..v.names }.hint(Action::Emote);
    let how = match device {
        Device::Keyboard => "point with the mouse or press a number",
        Device::Gamepad => "tilt the same stick",
        Device::Wheel => "press the arrows",
    };
    let list = panel(800.0).kids(places).kids([
        space(8.0),
        medium(format!("While playing, hold {button} and {how}. A short tap does the last one again."), 20.0, DIM).wrap(740.0).inset(),
        medium("At the wheel you use one hand, on foot all of you. There are more dances in the shop.", 20.0, DIM).wrap(740.0).inset(),
    ]);
    let portrait = portrait(v.settings).kids([spring(), rows.button(Id::Back, "Back", 30.0)]);
    let mut both = line(22.0).kids([list, portrait]);
    both.node.align_items = AlignItems::Stretch;
    vec![heading("EMOTES"), both]
}

fn shown_name(r: &Row) -> &str {
    match &*r.name {
        "" if r.you => "You, name hidden",
        "" => "Name hidden",
        name => name,
    }
}

/// In seconds, with the strokes in golf.
fn score(r: &Row, road: sim::Road, mode: Mode) -> f32 {
    let finish = protocol::Finish { ticks: r.ticks, strokes: r.strokes, style_strokes: r.style_strokes, helped: false };
    let score = protocol::Score { finish, holed: true, won: None, points: 0 };
    if mode == Mode::Golf { score.total(road) } else { score.seconds() }
}

/// The best rounds, and which of them to look at.
fn records(v: &View, rows: Rows) -> Vec<El> {
    let (b, c) = (v.boards, v.boards.choice.plain());
    let (class, ranked) = match c.class {
        Class::Cars => ("Cars", "cars"),
        Class::Bikes => ("Motorcycles", "motorcycles"),
        Class::One(_) => ("One vehicle", c.car.spec().name),
    };
    let (putts, runs) = (c.road == sim::Road::PuttPalace, c.road == sim::Road::CutUp);
    let ranked = if putts { "golf carts" } else { ranked };
    let golf = c.mode == Mode::Golf && !putts;
    let cell = |width: f32, right: bool, el: El| {
        El::new(Node {
            width: px(width),
            flex_shrink: 0.0,
            overflow: Overflow::clip(),
            justify_content: if right { JustifyContent::End } else { JustifyContent::Start },
            ..default()
        })
        .kids([el])
    };
    let strip = |r: &Row, ink: Color, dim: Color| {
        let name = shown_name(r);
        let tag = if r.name.is_empty() { String::new() } else { format!("#{:02x}{:02x}", r.tag[0], r.tag[1]) };
        let score = score(r, c.road, c.mode);
        let name = if r.name.is_empty() { medium(name, 25.0, dim) } else { bold(name, if name.chars().count() > 12 { 21.0 } else { 25.0 }, ink) };
        let mut all = vec![
            cell(54.0, true, bold(r.rank.to_string(), 25.0, ink)),
            cell(300.0, false, name),
            cell(62.0, false, medium(tag, 18.0, dim)),
        ];
        // All the same in mini golf.
        all.extend((!putts).then(|| cell(if runs { 130.0 } else { 150.0 }, false, medium(CarKind::from_index(r.car).spec().name, 20.0, dim))));
        all.push(spring());
        if putts || runs {
            let seconds = r.ticks / sim::TICK_RATE;
            all.push(cell(60.0, true, medium(format!("{}:{:02}", seconds / 60, seconds % 60), 21.0, dim)));
            let points = sim::Outcome { ticks: r.ticks, strokes: r.strokes, style_strokes: r.style_strokes }.points();
            let result = if runs { crate::finale::thousands(points) } else { format!("{} strokes", r.strokes) };
            all.push(cell(if runs { 118.0 } else { 140.0 }, true, bold(result, 25.0, ink)));
            return all;
        }
        if golf {
            all.push(cell(44.0, true, medium(r.strokes.to_string(), 21.0, dim)));
        }
        all.push(cell(92.0, true, bold(format!("{score:.2}"), 25.0, ink)));
        all
    };
    let shown = b.rows().iter().enumerate().skip(v.menu.scroll).take(BOARD_ROWS).map(|(i, r)| {
        let id = Id::Record(i as u8);
        let row = rows.row(id, 41.0);
        // The one that "Drive this" means.
        let row = if v.menu.record == Some(id) && !rows.focused(id) { row.fill(CREAM.with_alpha(0.12)) } else { row };
        row.kids(strip(r, rows.ink(id, if r.you { ACCENT } else { CREAM }), rows.ink(id, DIM)))
    });
    let mut list = El::new(Node {
        width: percent(100),
        height: px(BOARD_ROWS as f32 * 41.0),
        flex_direction: FlexDirection::Column,
        ..default()
    })
    .fill(EMPTY.with_alpha(0.35));
    let note = |t: &str| [space(12.0), medium(t, 24.0, CREAM).wrap(800.0).inset()];
    list = match (&b.listing, &b.problem) {
        _ if v.settings.server.is_empty() => {
            let said = "The leaderboards are on a server, and you haven't chosen one yet. On Zoomer's own your solo rounds go on them with your name. You can turn that off in Settings.";
            let mut button = rows.button(Id::HomeBoards, "Use Zoomer's server", 36.0);
            (button.node.width, button.node.margin) = (px(380), UiRect::new(px(16), px(0), px(18), px(0)));
            list.kids(note(said)).kids([button])
        }
        (_, Some(why)) if b.rows().is_empty() => list.kids(note(why)),
        (None, _) => list.kids(note("Looking...")),
        (Some(l), _) if l.rows.is_empty() && c.friends => list.kids(note("None of your friends are on this board yet, or they hide their name.")),
        (Some(l), _) if l.rows.is_empty() && c.solo && c.class == Class::Bikes => {
            list.kids(note("No motorcycle is on this board yet. Ride one for the weekly leaderboard to be the first."))
        }
        (Some(l), _) if l.rows.is_empty() && c.solo => list.kids(note("Nobody is on this board yet. Play solo for the weekly leaderboard to be the first.")),
        (Some(l), _) if l.rows.is_empty() && !b.takes_matches() => list.kids(note("This server does not keep the results of matches.")),
        (Some(l), _) if l.rows.is_empty() => list.kids(note("Nobody has finished a match like this yet.")),
        _ => list.kids(shown),
    };
    let total = b.listing.as_ref().map_or(0, |l| l.total);
    let first = v.menu.scroll;
    let count = match b.rows().len() {
        0 => String::new(),
        n => format!("{} to {} of {total}", first + 1, (first + BOARD_ROWS).min(n)),
    };
    let mut title = line(16.0).kids([
        bold(if runs || c.road == sim::Road::Downhill { format!("{}, {ranked}", road_name(c.road, c.mode.into())) } else { format!("{}, {}, {ranked}", c.road.name(), mode_name(c.road, c.mode.into()).to_lowercase()) }, 30.0, CREAM),
        spring(),
        medium(count, 20.0, DIM),
    ]);
    title.node.padding = UiRect::axes(px(16), px(0));

    // The player's own place, unless it is to be seen above.
    let seen = b.rows().iter().skip(first).take(BOARD_ROWS).any(|r| r.you);
    let own = b.listing.as_ref().and_then(|l| l.you.as_ref()).filter(|_| !seen);
    let mut you = El::new(Node {
        width: percent(100),
        height: px(41),
        padding: UiRect::axes(px(16), px(0)),
        align_items: AlignItems::Center,
        column_gap: px(16),
        ..default()
    });
    you = match own {
        Some(r) => you.fill(EMPTY.with_alpha(0.6)).kids(strip(r, ACCENT, DIM)),
        None if seen || b.listing.is_none() => you,
        None if v.settings.shown == Shown::Off => you.kids([medium("You left the leaderboards in Settings", 21.0, DIM)]),
        None => you.kids([medium("You are not on this board", 21.0, DIM)]),
    };
    let focused = v.menu.focus.and_then(|f| if let Id::Record(i) = f { b.rows().get(usize::from(i)) } else { None });
    let watch = match focused {
        _ if b.is_fetching() => "Getting the round...",
        Some(r) if b.can_watch(r) => &format!("{} Watch this round", v.names.confirm()),
        Some(_) if c.solo => "Only the best rounds are kept to be watched",
        Some(_) => "Matches can't be watched",
        None if c.solo && !b.rows().is_empty() => "Choose a round to watch it",
        None => "",
    };
    let proof = if c.solo {
        "Played alone. The server played every one of these rounds again and got the same result."
    } else {
        "From matches. The server saw these drives but did not play them again, so they are less certain than rounds played alone. Style does not count here."
    };
    let board = panel(890.0).kids([
        title,
        list,
        you,
        medium(watch, 20.0, ACCENT).inset(),
        medium(proof, 19.0, DIM).wrap(840.0).inset(),
    ]);
    let when = match c.ago {
        Some(0) => "This week",
        Some(_) => "Last week",
        None => "All time",
    };
    let choice = |id, label: &str, value: &str| {
        let mut row = rows.choice(id, label, value);
        row.node.height = px(45);
        row
    };
    let weather = if c.weather == sim::Weather::Rain { "Rain" } else { "Clear" };
    // Mini golf, Cut Up and Downhill are only ranked alone, and there is nothing to choose about their course and traffic. The rows
    // above the mode stay where they are, as somebody steps through that.
    let set = |label: &str, value: &str| {
        let mut row = among(label, value.into());
        row.node.height = px(45);
        row
    };
    let special = c.is_special();
    let mut choices = vec![
        if special { set("Rounds", "Solo") } else { choice(Id::Kind, "Rounds", if c.solo { "Solo" } else { "Matches" }) },
        choice(Id::Crowd, "Players", if c.friends { "Friends" } else { "Everyone" }),
        choice(Id::When, "From", when),
        if special { set("Course", road_name(c.road, c.mode.into())) } else { choice(Id::Road, "Course", c.road.name()) },
        choice(Id::Mode, "Mode", mode_name(c.road, c.mode.into())),
    ];
    if !special {
        choices.push(choice(Id::Density, "Traffic", ["Light", "Medium", "Heavy", "None"][c.density.min(3)]));
    }
    // Nothing breaks on either, and it is always clear.
    if !runs && c.road != sim::Road::Downhill {
        choices.extend([choice(Id::Harm, "Damage", c.harm.name()), choice(Id::Weather, "Weather", weather)]);
    }
    if !putts {
        choices.push(choice(Id::Class, "Ranking", class));
    }
    if let Class::One(_) = c.class
        && !putts
    {
        choices.push(choice(Id::Car, "Vehicle", c.car.spec().name));
    }
    // Whether that would really be the same round as theirs.
    let picked = v.menu.record.and_then(|r| if let Id::Record(i) = r { b.rows().get(usize::from(i)) } else { None });
    let car = b.car_for(v.settings).spec().name;
    let (can, note) = match picked.filter(|r| b.can_watch(r)) {
        _ if b.is_fetching() => (false, "Getting the round...".into()),
        _ if !c.solo => (false, "Matches have traffic of their own".into()),
        _ if putts && b.week_shown().is_some() => (true, "The same nine holes, in a golf cart".into()),
        _ if c.road == sim::Road::Downhill && b.week_shown().is_some() => (true, format!("The same hill, in your {car}")),
        _ if b.week_shown().is_some() => (true, format!("Same traffic as theirs, in your {car}")),
        Some(r) => (true, format!("The traffic {} had, in your {car}", if r.name.is_empty() { "they" } else { &r.name })),
        None => (false, "Choose one of the best rounds first".into()),
    };
    let drive = if can { rows.button(Id::DriveThis, "Drive this", 36.0) } else { rows.waiting("Drive this", 36.0) };
    let mut choices = panel(540.0).kids(choices).kids([spring(), drive, medium(note, 19.0, DIM).inset(), rows.button(Id::Back, "Back", 30.0)]);
    // As high as with every row there can be, so that nothing moves when one comes.
    choices.node.min_height = px(575);
    let mut both = line(22.0).kids([board, choices]);
    both.node.align_items = AlignItems::Stretch;
    vec![heading("LEADERBOARDS"), both]
}

/// Who is driving? Asked once, before the main menu.
fn hello(v: &View, rows: Rows) -> Vec<El> {
    let who = &v.settings.driver;
    let name = cast::ready_made(who).map_or("Your own", |i| cast::CAST[i].name);
    let note = match v.menu.missing(v.settings) {
        Some(Id::Name) => "Others see your name on the course, and on the public leaderboards.",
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
    ])
    // Somebody who has played before wonders why they are asked.
    .kids(trouble(v.settings).map(|text| medium(text, 21.0, CREAM).wrap(740.0).inset()))
    .kids([
        medium("The game asks GitHub for newer versions. The settings turn that off.", 18.0, DIM).inset(),
        spring(),
        rows.button(Id::Meet, "Let's go", 46.0),
        rows.button(Id::Quit, "Quit", 30.0),
    ]);
    let mut both = line(22.0).kids([form, portrait(v.settings)]);
    both.node.align_items = AlignItems::Stretch;
    vec![heading("WHO'S DRIVING?"), both]
}

/// The driver, and what they are like.
pub fn portrait(settings: &Settings) -> El {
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

/// Outside any lobby: open one or join one.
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
        let why = if full { "The server is full right now. Solo still works" } else { "No new lobbies on this server" };
        own.kids([rows.waiting("Open a lobby", 40.0), medium(why, 20.0, DIM).inset()])
    };
    if listing.gate == Gate::Open {
        own = own.kids([
            space(10.0),
            rows.field(Id::Code, "Lobby code", &v.menu.code, "from a friend", 260.0),
            {
                let mut actions = line(10.0).kids([
                    {
                        let mut join = if v.menu.code.is_empty() {
                            rows.waiting("Join", 40.0)
                        } else {
                            rows.button(Id::Join, "Join", 40.0)
                        };
                        (join.node.width, join.node.flex_grow) = (Val::Auto, 1.0);
                        join
                    },
                    {
                        let mut paste = rows.button(Id::PasteInvite, "Paste", 30.0);
                        paste.node.width = Val::Auto;
                        paste
                    },
                ]);
                actions.node.width = percent(100);
                actions
            },
        ]);
    }
    own = own.kids([spring(), friends_button(v, rows, 30.0), rows.button(Id::Back, "Back", 30.0)]);
    let mut both = line(22.0).kids([lobbies(v, rows), own]);
    both.node.align_items = AlignItems::Stretch;
    let mut all = vec![heading("MULTIPLAYER")];
    all.extend(rejoin(v, rows));
    all.push(both);
    all.extend(crate::net::is_readable(&v.settings.server).then(|| medium(READABLE, 22.0, PINK).inset()));
    all.extend(problem(v.session));
    all
}

/// Back to where we just were, for as long as that is still there.
fn rejoin(v: &View, rows: Rows) -> Option<El> {
    let left = v.menu.can_rejoin(v.settings, v.session)?;
    let lobby = v.session.listing.lobbies.iter().find(|l| l.code == left.code);
    let words = format!("Rejoin {}", left.name);
    let size = if left.name.chars().count() > 16 { 30.0 } else { 36.0 };
    let about = match lobby {
        Some(l) if l.players >= l.seats => "It is full right now",
        Some(l) if l.playing && sim::Road::from_index(l.road).is_meet() => "The meet goes on",
        Some(l) if l.playing => "They are in a match",
        Some(l) if l.locked => "It asks for the password",
        _ => "",
    };
    let full = lobby.is_some_and(|l| l.players >= l.seats);
    let row = if full { rows.waiting(&words, size) } else { rows.button(Id::Rejoin, &words, size) };
    Some(panel(1442.0).kids([row.kids([spring(), medium(about, 21.0, if full { DIM } else { rows.ink(Id::Rejoin, DIM) })])]))
}

pub fn padlock(color: Color) -> El {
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

/// Open, or crossed out as long as something is hidden.
fn eye(color: Color, open: bool) -> El {
    let middle = |width: f32, height: f32| Node {
        position_type: PositionType::Absolute,
        left: px((30.0 - width) / 2.0),
        top: px((24.0 - height) / 2.0),
        width: px(width),
        height: px(height),
        ..default()
    };
    // A square that stands on its corner, with the upper and the lower one round.
    let lids = Node {
        border: UiRect::all(px(2.5)),
        border_radius: BorderRadius::top_left(px(16)).with_bottom_right(px(16)),
        ..middle(20.0, 20.0)
    };
    let pupil = Node { border_radius: BorderRadius::MAX, ..middle(8.0, 8.0) };
    let turned = |el: El| El { turn: 45.0, ..el };
    El::new(Node { width: px(30), height: px(24), flex_shrink: 0.0, ..default() })
        .kids([turned(El::new(lids).edge(color)), El::new(pupil).fill(color)])
        .kids((!open).then(|| turned(El::new(middle(3.0, 30.0)).fill(color))))
}

fn eye_button(v: &View, rows: Rows, width: f32, height: f32) -> El {
    let mut button = rows.row(Id::Eye, height).kids([eye(rows.ink(Id::Eye, CREAM), v.menu.reveal)]);
    button.node.width = px(width);
    button.node.padding = UiRect::ZERO;
    button.node.justify_content = JustifyContent::Center;
    button
}

/// The field for a password, and the eye that shows it.
fn password(v: &View, rows: Rows, hint: &str) -> El {
    let mut field = rows.field(Id::Password, "Password", &hidden(v, &v.menu.password), hint, 420.0);
    (field.node.width, field.node.flex_grow, field.node.flex_shrink) = (Val::Auto, 1.0, 1.0);
    line(4.0).kids([field, eye_button(v, rows, 56.0, 54.0)])
}

/// Of a server whose address begins with `ws://`.
const READABLE: &str = "Not encrypted: others on the way there can read passwords and chat, and hear voices.";

/// The first time, before anything is sent to any server.
fn first_server(rows: Rows) -> Vec<El> {
    let said = |text: &str| medium(text, 22.0, CREAM).wrap(790.0).inset();
    vec![
        heading("PLAY ONLINE"),
        panel(860.0).kids([
            said("Zoomer has a public server. Friends join your lobby from the list or with its code. Strangers can too, unless you give it a password."),
            space(8.0),
            said("Others see your name and can chat with you. Voice is off until you turn it on. You can mute, block or report anybody."),
            space(8.0),
            said("Solo rounds go on its leaderboards with your name. You can turn that off in Settings."),
            space(8.0),
            medium(crate::net::HOME, 20.0, DIM).inset(),
            space(10.0),
            rows.button(Id::Home, "Play on this server", 46.0),
            rows.button(Id::Elsewhere, "Another server", 36.0),
            rows.button(Id::Back, "Back", 30.0),
        ]),
    ]
}

/// Which server to play on.
fn host(v: &View, rows: Rows) -> Vec<El> {
    let typed = &v.menu.host;
    let invite = super::parse_invite(typed);
    let server = invite.as_ref().map_or(typed.as_str(), |(s, _)| s.as_str());
    let fits = invite.is_some() || crate::net::known_as(typed).is_some();
    let joins = format!("This lobby is on {}. Whoever runs that server can see your IP address. Only join if you trust them.", server.trim());
    let (word, ink) = match typed.is_empty() {
        true => ("Ask the friend you want to play with, or paste their invite.", DIM),
        false if crate::net::is_readable(server) => (READABLE, PINK),
        false if invite.is_some() && crate::net::known_as(server).as_deref() != Some(crate::net::HOME) => (&*joins, CREAM),
        false if invite.is_some() => ("Joins that lobby on Zoomer's own server.", DIM),
        false if fits => ("Lobbies, friends and leaderboards are all on this server.", DIM),
        false => ("That doesn't look like an address.", PINK),
    };
    let go = if invite.is_some() { "Join lobby" } else { "Go there" };
    vec![
        heading("WHICH SERVER?"),
        panel(860.0).kids([
            rows.field(Id::Host, "Address", typed, "golf.example.com", 600.0),
            medium(word, 22.0, ink).wrap(790.0).inset(),
            space(10.0),
            {
                let mut actions = line(10.0).kids([
                    {
                        let mut button = if fits { rows.button(Id::Visit, go, 46.0) } else { rows.waiting(go, 46.0) };
                        (button.node.width, button.node.flex_grow) = (Val::Auto, 1.0);
                        button
                    },
                    {
                        let mut paste = rows.button(Id::PasteInvite, "Paste", 30.0);
                        paste.node.width = Val::Auto;
                        paste
                    },
                ]);
                actions.node.width = percent(100);
                actions
            },
        ])
        // The way back for whoever has tried another one.
        .kids((typed != crate::net::HOME).then(|| rows.button(Id::Home, "Zoomer's own server", 30.0)))
        .kids([rows.button(Id::Back, "Back", 30.0)]),
    ]
}

/// How wide the name of a course may be in the list of lobbies.
const WHERE: f32 = 184.0;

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
            // One can join at any time.
            _ if l.playing && !full && sim::Road::from_index(l.road).is_meet() => "Open",
            _ if l.playing => "Playing",
            0 => "Empty",
            _ if full => "Full",
            _ => "Waiting",
        };
        let road = sim::Road::from_index(l.road);
        let is_party = protocol::Event { mode: l.mode, road: l.road } == protocol::Event::PARTY;
        let (what, how) = if is_party { ("Party Night", "") } else { (road_name(road, l.mode), mode_name(road, l.mode)) };
        // Once is enough.
        let how = if how == what { "" } else { how };
        let lock = if l.locked { padlock(ink) } else { El::new(default()) };
        let size = if l.name.chars().count() > 18 { 21.0 } else { 25.0 };
        Some(rows.row(id, 52.0).kids([
            cell(22.0, lock),
            cell(280.0, bold(&l.name, size, ink)),
            cell(WHERE, medium(what, 21.0, dim)),
            cell(90.0, medium(how, 21.0, dim)),
            cell(84.0, medium(state, 21.0, dim)),
            spring(),
            line(8.0).kids([medium(bots_name(l.bots), 18.0, dim), bold(format!("{}/{}", l.players, l.seats), 25.0, ink)]),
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
        Find::Offline(why) if why == protocol::NEWER => list.kids([
            space(12.0),
            note(why),
            space(8.0),
            if v.updates.is_on() {
                rows.button(Id::OpenUpdate, "Get the update", 36.0)
            } else {
                rows.button(Id::OpenPage, "Open the download page", 36.0)
            },
        ]),
        Find::Offline(why) => list.kids([
            space(12.0),
            note(why),
            medium("Trying again every few seconds. You can always play alone", 20.0, DIM).inset(),
            space(8.0),
            rows.button(Id::Elsewhere, "Another server", 36.0),
        ]),
        Find::Online if listing.gate != Gate::Open => {
            let empty = v.menu.password.is_empty();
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
                password(v, rows, ""),
                medium(word, 20.0, ink).inset(),
                space(8.0),
                if empty || listing.checking {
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
        fields.push(password(v, rows, "none, so anyone can join"));
    }
    let mut all = vec![
        heading("NEW LOBBY"),
        panel(760.0).kids(fields).kids([
            medium("Everyone on the server sees the lobby and its name in the list.", 20.0, DIM).inset(),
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
    let name = lobby.map_or(format!("Lobby {}", v.menu.wanted), |l| l.name.clone());
    let mut title = line(16.0).kids([padlock(CREAM), bold(name, 27.0, CREAM)]);
    title.node.padding = UiRect::axes(px(16), px(0));
    let mut all = vec![
        heading("PASSWORD"),
        panel(760.0).kids([
            title,
            space(6.0),
            password(v, rows, ""),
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
fn hidden(v: &View, password: &str) -> String {
    if v.menu.reveal { password.into() } else { "*".repeat(password.chars().count()) }
}

const KEYS: [&str; 5] = ["1234567890", "qwertyuiop", "asdfghjkl'", "zxcvbnm,.?", "-_!@:/&()+"];

/// Letters to choose one by one, for those who hold a gamepad or a wheel.
fn board(v: &View, rows: Rows) -> Vec<El> {
    let Some(board) = v.menu.board else { return vec![] };
    let (title, text) = match board.field {
        Id::Name => ("YOUR NAME", v.settings.player_name.clone()),
        Id::Plate => ("LICENSE PLATE", v.menu.plate.clone()),
        Id::Server => ("SERVER ADDRESS", v.settings.server.clone()),
        Id::Host => ("SERVER ADDRESS", v.menu.host.clone()),
        Id::Code => ("LOBBY CODE", v.menu.code.clone()),
        Id::FriendCode => ("FRIEND CODE", v.menu.friend_code.clone()),
        Id::LobbyName => ("LOBBY NAME", v.menu.lobby_name.clone()),
        Id::Password => ("PASSWORD", hidden(v, &v.menu.password)),
        Id::HexCode => ("CODE OF A COLOR", v.menu.mixing.as_ref().map_or(String::new(), |m| m.typed.clone())),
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
    let (side, shown) = typed(board.field, &text, 0, 32.0, 34);
    let secret = board.field == Id::Password;
    let typed = El::new(Node {
        width: px(if secret { 726 } else { 794 }),
        height: px(58),
        padding: UiRect::axes(px(14), px(0)),
        align_items: AlignItems::Center,
        justify_content: side,
        overflow: Overflow::clip(),
        ..default()
    })
    .fill(INK)
    .kids(shown);
    let last = line(6.0).kids([
        key(Id::Shift, if board.capitals { "abc" } else { "ABC" }.into(), 154.0),
        key(Id::Key(' '), "Space".into(), 314.0),
        key(Id::Erase, "Erase".into(), 154.0),
        key(Id::Done, "Done".into(), 154.0),
    ]);
    let mut keys = column(6.0).kids([line(6.0).kids([typed]).kids(secret.then(|| eye_button(v, rows, 62.0, 58.0))), space(4.0)]).kids(letters).kids([last]);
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

pub fn print(rgb: u32) -> Color {
    Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub fn player_color(index: u8) -> Color {
    print(PLAYER_COLORS[index as usize % PLAYER_COLORS.len()].1)
}

/// The last things said, and a line to type in. `height` is for what was said.
pub(super) fn chat_box(v: &View, rows: Rows, width: f32, height: f32) -> El {
    let mut said = El::new(Node {
        width: percent(100),
        height: px(height),
        // Higher if what stands beside it is.
        flex_grow: 1.0,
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
    said = said.kids(lines[v.read.saturating_sub(8)..v.read].iter().map(|l| {
        let mut words = medium(&l.text, 21.0, CREAM).wrap(width);
        (words.node.flex_shrink, words.node.flex_basis, words.node.flex_grow) = (1.0, px(0), 1.0);
        let mut row = line(10.0).kids([bold(&l.name, 21.0, player_color(l.color)), words]);
        row.node.align_items = AlignItems::Start;
        row.node.flex_shrink = 0.0;
        row
    }));
    let below = chat::newer(lines.len() - v.read);
    if !below.is_empty() {
        let mut more = tag(&below, ACCENT, INK);
        (more.node.position_type, more.node.right, more.node.bottom) = (PositionType::Absolute, px(8), px(6));
        said = said.kids([more]);
    }
    panel(width).kids([said, rows.field(Id::Say, "Say", v.draft, &format!("Press {} to write", key("T")), width - 130.0)])
}

pub fn wanted_bots(room: &Room) -> String {
    bots(room.bots)
}

fn bots(wanted: protocol::Bots) -> String {
    match wanted.count {
        0 => "None".into(),
        n => format!("{n}, {}", wanted.skill.name()),
    }
}

fn bots_name(count: u8) -> String {
    match count {
        0 => String::new(),
        1 => "1 bot".into(),
        n => format!("{n} bots"),
    }
}

/// A word on a small label, next to a name.
pub fn tag(text: &str, fill: Color, ink: Color) -> El {
    El::new(Node { padding: UiRect::axes(px(8), px(0)), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() })
        .fill(fill)
        .kids([bold(text, 15.0, ink)])
}

/// `t` is how much smaller it all is than with four seats.
fn seat(v: &View, player: Option<&Player>, room: &Room, rows: Rows, t: f32) -> El {
    let slot = El::new(Node {
        width: percent(100),
        height: px(66.0 * t),
        padding: UiRect::axes(px(16), px(0)),
        align_items: AlignItems::Center,
        // As in the rows that can be chosen, so that all of them have the same columns.
        column_gap: px(16),
        ..default()
    })
    .fill(EMPTY.with_alpha(0.55));
    let Some(p) = player else {
        return slot.kids([dot(26.0, EMPTY), medium("Open seat", 24.0, DIM)]);
    };
    // The others' voices can be turned down right here. Choosing somebody leads to more.
    let id = Id::Person(p.id);
    let tuned = v.voice.tuned(p.id);
    let slot = if p.id != room.you && !p.bot {
        let row = rows.row(id, 66.0 * t);
        if rows.focused(id) { row } else { row.fill(EMPTY.with_alpha(0.55)) }
    } else {
        slot.fill(EMPTY)
    };
    let volume = match tuned {
        _ if p.who.is_some_and(|c| v.friends.is_blocked(c)) => "blocked".into(),
        // On a label of its own.
        t if t.muted => String::new(),
        t if t.volume != 1.0 => format!("voice {}", percents(t.volume)),
        _ => String::new(),
    };
    let word = if p.watching {
        "Watching"
    } else if v.session.waiting && p.playing && p.connected {
        "Playing"
    } else if !p.connected {
        "Offline"
    } else if p.ready && room.hosted() {
        "Ready"
    } else if p.reading {
        "At the results"
    } else if p.away {
        "Away"
    } else if p.ready {
        "Ready"
    } else if p.id == room.host {
        ""
    } else {
        "Not ready"
    };
    let state = if word == "Ready" { bold(word, 24.0, rows.ink(id, ACCENT)) } else { medium(word, 22.0, rows.ink(id, DIM)) };
    let talks = if p.id == room.you { v.voice.is_sending() } else { v.voice.is_talking(p.id) };
    let tag_text = name_tag(v, p);
    let friend = p.who.is_some_and(|c| v.friends.is_friend(c));
    // What is left for the name and what is below it: all of the row but the dot, the gaps, the microphone, the word at
    // the right, the bars and the three dots.
    let free = 391.0 - (word.len() as f32 * 11.0).max(75.0);
    let small = |text: &str| text.chars().count() as f32 * 8.9;
    // With the space before them.
    let alone: f32 = [&*tag_text, &*volume].into_iter().filter(|t| !t.is_empty()).map(|t| small(t) + 25.0).sum();
    let beside = alone + if friend { 65.0 } else { 0.0 } + if p.wins > 0 { 75.0 } else { 0.0 };
    // A wish has to be readable. For a long one the wins and "Friend" make room, and then its first words.
    let wish = p.suggests.filter(|_| p.id != room.host).map(events::event_name).map(|event| {
        let whole = format!("Would play {event}");
        match small(&whole) {
            wide if wide <= free - beside => (whole, true),
            wide if wide <= free - alone => (whole, false),
            _ => (shorten(&event, ((free - alone) / 8.9).max(16.0) as usize), small(&event) <= free - beside),
        }
    });
    let extras = wish.as_ref().is_none_or(|w| w.1);
    let mut notes = vec![wish.as_ref().map_or(room.setup.car(p.car).spec().name, |w| &w.0)];
    notes.extend([&*tag_text, &*volume].into_iter().filter(|t| !t.is_empty()));
    let quiet = muted(v, p);
    let tags = [(p.id == room.you, 57.0), (p.bot, 57.0), (p.id == room.host, 65.0), (quiet, 80.0)];
    let (called, size) = fitting(&p.name, free - tags.iter().filter(|t| t.0).map(|t| t.1).sum::<f32>());
    let mut name = line(10.0).kids([bold(called, size * t, rows.ink(id, CREAM))]);
    if p.id == room.you {
        name = name.kids([tag("YOU", CREAM, INK)]);
    }
    if p.bot {
        name = name.kids([tag("BOT", DIM, INK)]);
    }
    if p.id == room.host {
        // Its own color would vanish on a row that has focus.
        let (fill, ink) = if rows.focused(id) { (INK, ACCENT) } else { (ACCENT, INK) };
        name = name.kids([tag("HOST", fill, ink)]);
    }
    name = name.kids(quiet.then(|| tag("MUTED", PINK, CREAM)));
    slot.kids([
        dot(26.0, player_color(p.color)),
        column(-4.0).kids([
            name,
            line(12.0)
                .kids([medium(notes.join("   "), 18.0 * t.max(0.85), rows.ink(id, DIM))])
                .kids((extras && p.wins > 0).then(|| bold(wins(p.wins), 18.0, rows.ink(id, ACCENT))))
                .kids((extras && friend).then(|| medium("Friend", 18.0, rows.ink(id, ACCENT)))),
        ]),
        spring(),
        if talks { talking(rows.ink(id, ACCENT)) } else { El::new(default()) },
        state,
        connection(v, p, rows),
        // Empty for oneself and for bots, so that what is before it stands in one column.
        if p.id != room.you && !p.bot { more(rows.ink(id, DIM)) } else { El::new(Node { width: px(5), flex_shrink: 0.0, ..default() }) },
    ])
}

/// A name and the size of its letters, so that it takes up no more than this: smaller first, and then without its middle.
fn fitting(name: &str, room: f32) -> (String, f32) {
    // In parts of the size. Capitals are wider than most, and some letters twice as wide.
    let wide = |c: char| match c {
        'W' | 'M' | 'm' | 'w' => 0.9,
        'i' | 'l' | 'j' | 'I' | 't' | 'f' | 'r' | ' ' | '.' => 0.4,
        c if c.is_ascii_lowercase() => 0.57,
        c if c.is_ascii() => 0.68,
        _ => 1.0,
    };
    let width = |text: &str, size: f32| text.chars().map(wide).sum::<f32>() * size;
    if let Some(size) = [27.0, 23.0].into_iter().find(|size| width(name, *size) <= room) {
        return (name.into(), size);
    }
    let shorter = (6..name.chars().count()).rev().map(|most| shorten(name, most));
    (shorter.clone().find(|n| width(n, 21.0) <= room).or(shorter.last()).unwrap_or(name.into()), 21.0)
}

/// How good their connection is, and in milliseconds only if that is poor. There is always as much room for it.
/// Without a connection of one's own nobody knows.
fn connection(v: &View, p: &Player, rows: Rows) -> El {
    let id = Id::Person(p.id);
    let mut place = column(1.0);
    (place.node.width, place.node.flex_shrink, place.node.align_items) = (px(52), 0.0, AlignItems::Center);
    let known = p.connected && !p.bot && !v.session.alone && !v.session.reconnecting && !v.session.silent;
    let Some(signal) = v.session.signal(p.id).filter(|_| known) else { return place };
    place.kids(match signal {
        Signal::Good => vec![signal_icon(3, rows.ink(id, CREAM))],
        Signal::Fair => vec![signal_icon(2, rows.ink(id, CREAM))],
        Signal::Poor { tens } => {
            let took = if tens >= Signal::MOST { "over 1 s".into() } else { format!("{} ms", u32::from(tens) * 10) };
            vec![signal_icon(1, rows.ink(id, PINK)), medium(took, 16.0, rows.ink(id, CREAM))]
        }
    })
}

/// Of this evening in this lobby.
fn wins(count: u8) -> String {
    if count == 1 { "1 win".into() } else { format!("{count} wins") }
}

/// Three dots: there is a menu behind this.
fn more(color: Color) -> El {
    column(4.0).kids([0; 3].map(|_| dot(5.0, color)))
}

fn muted(v: &View, p: &Player) -> bool {
    v.voice.tuned(p.id).muted && !p.who.is_some_and(|c| v.friends.is_blocked(c))
}

/// Everybody who is here to play the next match.
fn present(room: &Room) -> impl Iterator<Item = &Player> {
    room.players.iter().filter(|p| p.connected && !p.away)
}

/// The host starts the match once everyone else who is still here is ready.
pub fn can_start(room: &Room) -> bool {
    room.setup.is_meet() || present(room).all(|p| p.id == room.host || p.ready) && present(room).count() > 1
}

/// Or counts down once most of the people are.
pub fn can_count_down(room: &Room) -> bool {
    let people = || present(room).filter(|p| !p.bot);
    present(room).count() > 1 && people().filter(|p| p.id == room.host || p.ready).count() * 2 > people().count()
}

/// The numbers before a match, for everybody to see.
fn countdown(v: &View) -> Option<El> {
    let left = v.session.starts_in?;
    let mut el = line(14.0).fill(INK).kids([medium("Starts in", 24.0, CREAM), bold(format!("{:.0}", left.ceil()), 40.0, ACCENT)]);
    (el.node.height, el.node.padding) = (px(50), UiRect::axes(px(16), px(0)));
    Some(el)
}

fn room(v: &View, room: &Room, rows: Rows) -> Vec<El> {
    let host = room.you == room.host;
    let bots = room.players.iter().filter(|p| p.bot).count();
    let alone = room.players.iter().filter(|p| p.connected).count() < 2;
    let me = room.players.iter().find(|p| p.id == room.you);
    // Whoever has left a match is only on its card.
    let players: Vec<&Player> = room.players.iter().filter(|p| !p.has_left()).collect();
    let seats = (room.seats as usize).max(players.len());
    let house = &v.session.house;

    // Only where the server has made sure who we are, and tells the others.
    let known = me.is_some_and(|p| p.who.is_some());
    let people = panel(660.0).kids([
        line(20.0).kids([
            column(-2.0).kids([
                medium("Lobby code", 22.0, DIM),
                match v.menu.copied_lobby {
                    Some((true, _)) => medium("Copied. Send it to a friend", 18.0, ACCENT),
                    Some((false, _)) => medium("The clipboard can't be used right now", 18.0, PINK),
                    None => medium(
                        if room.locked { "Friends need the password too" } else { "Tell your friends" },
                        18.0,
                        DIM,
                    ),
                },
                {
                    let mut button = rows.button(Id::CopyLobby, "Copy invite", 22.0);
                    button.node.width = Val::Auto;
                    button.node.margin = UiRect::top(px(4));
                    button
                },
            ]),
            spring(),
            bold(room.code.to_uppercase(), if seats > 4 { 72.0 } else { 100.0 }, ACCENT),
        ]),
    ])
    // Only for those who have typed it: the server tells nobody.
    .kids(v.session.password.as_ref().filter(|_| room.locked).map(|p| {
        // The widest there can be has to fit too.
        let size = if p.0.chars().count() > 18 { 14.0 } else { 24.0 };
        line(12.0).kids([medium("Password", 22.0, DIM), bold(hidden(v, &p.0), size, CREAM), eye_button(v, rows, 44.0, 32.0)])
    }))
    .kids([
        column(if seats > 4 { 4.0 } else { 6.0 }).kids((0..seats).map(|i| seat(v, players.get(i).copied(), room, rows, if seats > 4 { 0.76 } else { 1.0 }))),
        line(16.0).kids([
            medium(
                match bots {
                    0 => format!("{} of {seats} players", players.len()),
                    n => format!("{} of {seats} players, {}", players.len() - n, bots_name(n as u8)),
                },
                20.0,
                DIM,
            ),
            spring(),
            {
                let mut button = friends_button(v, rows, 24.0);
                button.node.width = Val::Auto;
                button
            },
        ]),
    ])
    .kids(known.then(|| medium("Others can recognize you by your friend code, also under another name", 17.0, DIM)));

    let color = me.map_or("", |p| PLAYER_COLORS[p.color as usize % PLAYER_COLORS.len()].0);
    let mut options = panel(660.0).kids([rows.stepper(
        Id::Color,
        "Your color",
        [
            dot(26.0, me.map_or(DIM, |p| player_color(p.color))),
            bold(capital(color), 27.0, rows.ink(Id::Color, CREAM)),
        ],
    )])
    // A line about the golf carts needs some of the room.
    .kids(car_picker(v, rows, if room.setup.is_putt() && room.setup.carts { 46.0 } else { 78.0 }, false));
    options = options.kids([space(4.0)]).kids(events::next_up(room, v.menu.laying_out, rows)).kids([space(4.0)]);
    let counts = v.session.starts_in.is_some();
    options = options.kids([if v.session.waiting {
        rows.button(Id::Watch, "Watch the match", 46.0)
    } else if !host {
        let ready = me.is_some_and(|p| p.ready);
        rows.button(Id::Ready, if ready { "Not ready yet" } else { "I'm ready" }, 46.0)
    } else if counts {
        rows.button(Id::Countdown, "Stop the countdown", 40.0)
    } else if can_start(room) {
        rows.button(Id::StartMatch, "Start", 46.0)
    } else if can_count_down(room) {
        rows.button(Id::Countdown, "Start in 10 seconds", 40.0)
    } else {
        rows.waiting("Waiting for players", 38.0)
    }]);
    options = options.kids([match countdown(v) {
        Some(left) => left,
        None => {
            let when = match () {
                _ if v.session.waiting => "You play in the next one, once this match is over",
                _ if room.setup.is_meet() && (host || !room.hosted()) => "It starts at once. Whoever comes later drives right in",
                _ if host && !can_start(room) && can_count_down(room) => "Whoever isn't ready by then plays anyway",
                _ if host && alone && house.bots => "Wait for a friend, or add bots under Rules",
                _ if host && alone => "You need at least one more player",
                _ if host => "",
                _ if room.hosted() => "The host starts the match",
                _ if alone => "Waiting for at least one more player",
                _ => "The match starts when everyone is ready",
            };
            let mut el = line(0.0).kids([medium(when, 20.0, DIM).inset()]);
            el.node.height = px(50);
            el
        }
    }]);
    options = options.kids([rows.button(Id::Leave, "Leave the lobby", 30.0)]);

    let mut side_by_side = line(22.0);
    // Both end at the same height.
    side_by_side.node.align_items = AlignItems::Stretch;
    let mut left = column(14.0).kids([people]);
    if house.chat {
        // Bad news needs some of the room.
        let height = if v.session.error.is_some() { 80.0 } else if known { 100.0 } else { 124.0 };
        let mut chat = chat_box(v, rows, 660.0, height);
        chat.node.flex_grow = 1.0;
        left = left.kids([chat]);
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

pub fn hear_name(hear: protocol::Hear) -> &'static str {
    match hear {
        protocol::Hear::Natural => "Natural",
        protocol::Hear::All => "All talk",
        protocol::Hear::Nearby => "Nearby only",
        protocol::Hear::Off => "Off",
    }
}

pub fn hear_note(hear: protocol::Hear, getaway: bool) -> &'static str {
    match hear {
        protocol::Hear::Natural => "You hear everyone: close by from where they are, far away over the radio",
        protocol::Hear::All => "You hear everyone clearly and equally loud, wherever they are",
        protocol::Hear::Nearby if getaway => "Voices fade with distance, but all police hear each other and the robber",
        protocol::Hear::Nearby => "Voices fade with distance. Those who watch hear only each other",
        protocol::Hear::Off => "Nobody is heard until the match is over",
    }
}

fn percents(share: f32) -> String {
    format!("{:.0}%", share * 100.0)
}

pub fn capital(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

/// Best first. Golf goes by score and Race by time. Whoever did not finish comes
/// after everyone who did, and players with no result at all come last. Whoever only watched
/// or came in the meantime isn't among them.
pub fn ranking(players: &[Player], mode: Mode) -> Vec<&Player> {
    let mut sorted: Vec<&Player> = players.iter().filter(|p| p.playing || p.result.is_some()).collect();
    sorted.sort_by(|a, b| match (&a.result, &b.result) {
        (Some(x), Some(y)) => {
            let by_time = x.time.total_cmp(&y.time);
            let order = match mode {
                Mode::Golf => x.score.total_cmp(&y.score).then(by_time),
                // Of all the races only Cut Up has points.
                Mode::Race => y.points.cmp(&x.points).then(by_time),
            };
            y.holed.cmp(&x.holed).then(order)
        }
        (a, b) => b.is_some().cmp(&a.is_some()),
    });
    sorted
}

/// Below the results of a match: what to do now.
pub fn what_next(v: &View, room: &Room, rows: Rows, width: f32) -> El {
    // The room goes on behind this, and may be about something else by now.
    let now = v.room().unwrap_or(room);
    let mut actions = panel(width);
    if v.session.alone {
        return actions.kids([
            rows.button(Id::Again, "Go again", 38.0),
            rows.button(Id::Else, "Change the setup", 34.0),
            rows.button(Id::Leave, "Main menu", 28.0),
        ]);
    }
    actions = if now.you == now.host {
        actions.kids([
            rows.button(Id::Again, "Go again", 34.0),
            rows.button(Id::Else, "Pick something else", 34.0),
            rows.button(Id::ToLobby, "Back to the lobby", 28.0),
        ])
    } else if !now.hosted() {
        let ready = now.players.iter().any(|p| p.id == now.you && p.ready);
        actions.kids([
            rows.button(Id::Ready, if ready { "Wait, not yet" } else { "Go again" }, 38.0),
            rows.button(Id::ToLobby, "Back to the lobby", 28.0),
        ])
    } else {
        actions.kids([rows.button(Id::ToLobby, "Back to the lobby", 38.0)])
    };
    let people = || now.players.iter().filter(|p| !p.bot && p.connected);
    let back = people().filter(|p| !p.reading).count();
    let next = events::event_name(crate::net::to_wire(&now.setup).event());
    let next = if room.is_ceremony() && now.setup.is_party() || now.setup.road == room.setup.road && now.setup.kind() == room.setup.kind() && !now.setup.is_party() { String::new() } else { format!("Next: {next}.  ") };
    actions.kids([match countdown(v) {
        Some(left) => left,
        None if back > 0 && now.hosted() => medium(format!("{next}{back} of {} are back", people().count()), 20.0, ACCENT).inset(),
        None if !now.hosted() => medium("Goes on when everyone wants to", 20.0, DIM).inset(),
        None => medium("Take your time. Nobody is waiting yet", 20.0, DIM).inset(),
    }])
}

fn results(v: &View, room: &Room, rows: Rows) -> Vec<El> {
    let golf = room.setup.mode == Mode::Golf;
    let (putts, endless, chase) = (room.setup.is_putt(), room.setup.is_cut_up(), room.setup.is_getaway());
    let cell = |width: f32, el: El| {
        El::new(Node { width: px(width), justify_content: JustifyContent::End, ..default() }).kids([el])
    };
    // More than four rows are lower, and what is in them is smaller.
    let t = if ranking(&room.players, room.setup.mode).len() > 4 { 0.76 } else { 1.0 };
    let strip = |place: El, name: Vec<El>, cells: Vec<El>| {
        El::new(Node {
            width: percent(100),
            height: px(62.0 * t),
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
    } else if endless || chase {
        vec![cell(190.0, small(if chase { "Points" } else { "Best run" }))]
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
        // Choosing one of the others leads to more about them.
        let id = Id::Person(p.id);
        let (cream, dim) = (rows.ink(id, CREAM), rows.ink(id, DIM));
        let mut name = vec![dot(26.0, player_color(p.color)), bold(&p.name, if p.name.chars().count() > 12 { 27.0 } else { 30.0 } * t, cream)];
        if p.id == room.you {
            name.push(tag("YOU", CREAM, INK));
        } else if p.bot {
            name.push(tag("BOT", DIM, INK));
        } else if p.who.is_some_and(|c| v.friends.is_friend(c)) {
            // Says who it is as well as their number would, and leaves room for the longest name.
            name.push(medium("friend", 21.0, rows.ink(id, ACCENT)));
        } else {
            name.push(medium(name_tag(v, p), 18.0, dim));
        }
        name.extend(muted(v, p).then(|| tag("MUTED", PINK, CREAM)));
        name.extend((p.wins > 0).then(|| bold(wins(p.wins), 18.0, rows.ink(id, ACCENT))));
        name.extend((p.id != room.you && !p.bot).then(|| more(dim)));
        let value = |s: String| medium(s, 28.0 * t, cream);
        let best = |s: String| bold(s, 36.0 * t, if first { rows.ink(id, ACCENT) } else { cream });
        let cells = match finished {
            None if p.deaths >= sim::LIVES => vec![medium("DNF, out of lives", 24.0, dim)],
            None if endless || chase => vec![medium("No points", 24.0, dim)],
            None => vec![medium("Did not finish", 24.0, dim)],
            Some(r) if endless || chase => vec![cell(190.0, best(crate::finale::thousands(r.points)))],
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
        let row = strip(bold(place, 34.0 * t, if first { rows.ink(id, ACCENT) } else { cream }), name, cells);
        let row = if p.id == room.you || p.bot { row } else { row.spot(Spot::Item(id)) };
        row.fill(if rows.focused(id) { ACCENT } else { EMPTY.with_alpha(if first { 0.9 } else { 0.4 }) })
    });
    let cards = sorted.iter().filter(|_| putts).map(|p| {
        let id = Id::Person(p.id);
        let time = p.result.map_or(String::new(), |r| format!("{}:{:02}", r.time as u32 / 60, r.time as u32 % 60));
        let line = card::Line { name: p.name.clone(), color: Some(p.color), you: p.id == room.you, strokes: p.card.strokes.map(u32::from), note: time, gone: p.result.is_none() };
        let row = card::player(card::ALL, &line, rows.ink(id, CREAM));
        let row = if p.id == room.you || p.bot { row } else { row.spot(Spot::Item(id)) };
        row.fill(if rows.focused(id) { ACCENT } else { EMPTY.with_alpha(if p.id == room.you { 0.9 } else { 0.4 }) })
    });
    let cards: Vec<El> = cards.collect();
    let title = match winner {
        Some(p) if p.id == room.you => "YOU WIN!".into(),
        Some(p) => format!("{} wins", p.name).to_uppercase(),
        None if endless || chase => "NOBODY SCORED".into(),
        None => "NOBODY FINISHED".into(),
    };
    let here = room.setup.road.legend();
    let mut prize: Vec<El> = sorted
        .iter()
        .filter_map(|p| Some((p, p.result?.won?.spec().name)))
        .map(|(p, car)| match p.id == room.you {
            true => format!("You won {car}! It is in your garage"),
            false => format!("{} won {car}", p.name),
        })
        .map(|text| medium(text, 24.0, ACCENT).inset())
        .collect();
    if !putts && !endless && !chase && !v.settings.owns(here) && !sorted.iter().any(|p| p.result.is_some_and(|r| r.won == Some(here))) {
        let hint = format!("Still out there: {}. Steal it, then finish in it", here.spec().name);
        prize.push(medium(hint, 24.0, DIM).inset());
    }
    // Wide enough for the longest name in the widest letters.
    let talks = v.session.house.chat && !v.session.alone;
    // Everything below ends where the table does.
    let width = if golf { 1240.0 } else if talks { 1120.0 } else { 860.0 };
    let wide = if putts { card::WIDE + 40.0 } else { width };
    let actions = what_next(v, room, rows, 520.0);
    let counts = if golf {
        "Score is time plus 5 seconds a stroke. Style takes strokes off. Lowest wins."
    } else if endless {
        "Everybody's best single run"
    } else if chase {
        "All rounds together. Crime paid for whoever is on top."
    } else if room.setup.road.is_downs() {
        "Seconds for three laps. Fastest wins."
    } else if room.setup.road == sim::Road::BunkerHill {
        "Seconds for two laps. Fastest wins."
    } else {
        "Seconds to the end of the road. Fastest wins."
    };
    if v.session.alone {
        return vec![
            bold(&title, if title.chars().count() > 14 { 70.0 } else { 88.0 }, CREAM).shadow(5.0),
            panel(width).kids([header]).kids(table).kids([space(2.0), medium(counts, 20.0, DIM).inset()]),
            actions,
        ];
    }
    vec![
        bold(&title, if t < 1.0 { 56.0 } else if title.chars().count() > 14 { 70.0 } else { 88.0 }, CREAM).shadow(5.0),
        if putts {
            let mut under = line(20.0).kids([medium("Fewest strokes wins. With as many, the faster one does.", 20.0, DIM), spring(), card::legend()]);
            under.node.padding = UiRect::axes(px(16), px(4));
            panel(card::WIDE + 40.0).kids(card::head(card::ALL, None, "Time")).kids(cards).kids([under])
        } else { panel(width).kids([header]).kids(table).kids([
            space(2.0),
            medium(counts, 20.0, DIM).inset(),
        ])
        .kids(prize)
        .kids(v.boards.match_line().map(|text| medium(text, 24.0, ACCENT).inset())) },
        {
            let mut below = line(22.0);
            below.node.align_items = AlignItems::Stretch;
            below = below.kids([actions.kids([friends_button(v, rows, 28.0), rows.button(Id::Leave, "Leave the lobby", 28.0)])]);
            if talks { below.kids([chat_box(v, rows, wide - 542.0, 124.0)]) } else { below }
        },
    ]
}

fn pause(v: &View, rows: Rows) -> Vec<El> {
    // Alone against bots everything can wait.
    let online = v.session.status == Status::Playing && !v.session.alone;
    let looks_on = v.session.watching;
    let mut list = panel(520.0).kids([rows.button(Id::Resume, if looks_on { "Keep watching" } else { "Resume" }, 46.0)]);
    list = list.kids(looks_on.then(|| rows.button(Id::Unwatch, "Back to the lobby", 46.0)));
    if !online && !v.watching && !v.session.alone {
        list = list.kids([rows.button(Id::Restart, if v.meets { "Back to the entrance" } else { "Restart" }, 46.0)]);
    }
    if v.meets && !looks_on {
        list = list.kids([rows.choice(Id::Car, sort(v.settings.car), v.settings.car.spec().name)]);
        list = list.kids(v.keeps.map(|why| medium(why, 20.0, DIM).inset()));
        list = list.kids([rows.button(Id::Shop, "Shop", 46.0)]);
    }
    // Everybody can leave a meet, but only the host can end it.
    let closes = online && !looks_on && v.session.room.as_ref().is_some_and(|r| r.setup.is_meet() && r.you == r.host);
    let word = if v.menu.sure == Some(Id::CloseMeet) { "Really, for everybody?" } else { "Back to the lobby" };
    // It waits for the hands in the casino.
    let closing = table::closes(v.session);
    list = list.kids(closes.then(|| if closing { rows.waiting("Closes after this hand", 46.0) } else { rows.button(Id::CloseMeet, word, 46.0) }));
    list = list.kids([
        rows.button(Id::OpenSettings, "Settings", 46.0),
        friends_button(v, rows, 46.0),
        rows.button(Id::QuitToMenu, if online && v.menu.sure == Some(Id::QuitToMenu) { "Really leave?" } else if looks_on { "Leave the lobby" } else if online { if v.session.room.as_ref().is_some_and(|r| r.setup.is_meet()) { "Leave the meet" } else { "Leave the match" } } else if v.watching { "Stop watching" } else { "Main menu" }, 46.0),
    ]);
    let mut all = vec![heading(if online { "MENU" } else { "PAUSED" })];
    // Beside the list, because four players and a meet's extra rows are too much below each other.
    let mut beside = column(14.0);
    let mut voices_panel = None;
    let mut others = v.session.room.iter().flat_map(|r| r.players.iter().filter(|p| p.id != r.you && !p.bot)).peekable();
    if online && others.peek().is_some() {
        let voices = v.settings.voice && v.session.house.voice;
        let rows = others.map(|p| {
            let id = Id::Person(p.id);
            let volume = match v.voice.tuned(p.id) {
                _ if p.who.is_some_and(|c| v.friends.is_blocked(c)) => "Blocked".into(),
                t if t.muted => "Muted".into(),
                t if voices => percents(t.volume),
                _ => String::new(),
            };
            let row = if voices { rows.choice(id, &p.name, &volume) } else { rows.setting(id, &p.name, [bold(volume, 27.0, rows.ink(id, CREAM))]) };
            row.kids([more(rows.ink(id, DIM))])
        });
        let more = format!("{} Mute them and more", v.names.confirm());
        let note = if voices { format!("Left and right: how loud they are.   {more}") } else { more };
        voices_panel = Some(panel(860.0).kids(rows).kids([medium(note, 20.0, DIM).inset()]));
    }
    if online {
        let meet = v.session.room.as_ref().filter(|r| r.setup.is_meet());
        // Those who went straight in have never seen it.
        let code = meet.map(|r| line(14.0).kids([medium("Lobby code", 22.0, DIM), bold(r.code.to_uppercase(), 34.0, ACCENT)]));
        beside = beside.kids([panel(520.0).kids(code).kids([medium(if closing { table::CLOSES } else if meet.is_some() { "The meet goes on, and friends can drive right in" } else { "The match keeps going" }, 22.0, CREAM)])]);
    }
    let mut both = line(22.0).kids([list, beside.kids(voices_panel)]);
    both.node.align_items = AlignItems::FlexStart;
    all.push(both);
    all
}

// ---------------------------------------------------------------- Friends

/// Leads to the friends, and says if somebody there waits for an answer.
fn friends_button(v: &View, rows: Rows, size: f32) -> El {
    let id = Id::OpenFriends;
    let (waiting, here) = (v.friends.count_waiting(), v.friends.count_here());
    let mut button = rows.button(id, "Friends", size);
    if waiting > 0 {
        let (fill, ink) = if rows.focused(id) { (INK, ACCENT) } else { (ACCENT, INK) };
        button = button.kids([tag(&waiting.to_string(), fill, ink)]);
    } else if here > 0 {
        button = button.kids([medium(format!("{here} here"), (size * 0.6).max(18.0), rows.ink(id, DIM))]);
    }
    button
}

/// A short number that is theirs, wherever two go by the same name.
fn name_tag(v: &View, p: &Player) -> String {
    p.who.filter(|c| v.friends.is_ambiguous(*c, &p.name, v.session)).map_or(String::new(), short)
}

fn short(code: Code) -> String {
    let [a, b, ..] = code.tag();
    format!("#{a:02x}{b:02x}")
}

fn called(name: &str) -> &str {
    if name.is_empty() { "Somebody" } else { name }
}

/// Where a friend is, in a few words.
fn place_of(v: &View, spot: &protocol::Spot) -> String {
    match spot {
        protocol::Spot::Menu => "In the menu".into(),
        protocol::Spot::Alone => "Playing alone".into(),
        protocol::Spot::Room { code, .. } if v.session.room.as_ref().is_some_and(|r| r.code == *code) => "Here with you".into(),
        protocol::Spot::Room { name, playing: true, .. } => format!("Playing in {name}"),
        protocol::Spot::Room { name, .. } => format!("In {name}"),
    }
}

/// How asking, inviting and the rest went.
fn answer(v: &View) -> El {
    match (&v.friends.problem, &v.friends.done) {
        (Some(why), _) => medium(why, 21.0, PINK),
        (None, Some(done)) => medium(done, 21.0, ACCENT),
        _ => medium("", 21.0, DIM),
    }
}

/// A list of people with room for `FRIEND_ROWS`, and which of them are in view.
fn people(v: &View, rows: Rows, all: &[Entry], empty: &str) -> [El; 2] {
    let cell = |width: f32, el: El| {
        El::new(Node { width: px(width), flex_shrink: 0.0, overflow: Overflow::clip(), ..default() }).kids([el])
    };
    let shown = all.iter().skip(v.menu.scroll).take(FRIEND_ROWS).map(|e| {
        let id = Id::Pal(e.code.0);
        let (ink, dim, lit) = (rows.ink(id, CREAM), rows.ink(id, DIM), rows.ink(id, ACCENT));
        let spot = v.friends.spot(e.code);
        let mut end = El::new(default());
        let (words, color) = match e.group {
            _ if v.friends.is_blocked(e.code) => ("Blocked".into(), dim),
            Group::Invites => {
                let lobby = v.friends.invitation(e.code).map_or("", |i| &i.invitation.lobby);
                (format!("Invites you to {lobby}"), lit)
            }
            Group::Wants => ("Wants to be friends".into(), lit),
            Group::Nearby => ("In this lobby".into(), dim),
            Group::Away => ("Not here".into(), dim),
            Group::Asked => ("No answer yet".into(), dim),
            Group::Here => (spot.map_or(String::new(), |s| place_of(v, s)), ink),
        };
        if let (Group::Here, Some(protocol::Spot::Room { players, seats, locked, .. })) = (e.group, spot) {
            end = line(10.0).kids(locked.then(|| padlock(dim))).kids([bold(format!("{players}/{seats}"), 22.0, dim)]);
        }
        let tag = if e.name.is_empty() || e.group == Group::Wants || v.friends.is_ambiguous(e.code, &e.name, v.session) {
            short(e.code)
        } else {
            String::new()
        };
        let away = matches!(e.group, Group::Away | Group::Asked);
        let name = called(&e.name);
        let size = if name.chars().count() > 12 { 21.0 } else { 25.0 };
        rows.row(id, 52.0).kids([
            dot(14.0, if spot.is_some() { lit } else { rows.ink(id, EMPTY) }),
            cell(276.0, bold(name, size, if away { dim } else { ink })),
            cell(62.0, medium(tag, 18.0, dim)),
            cell(360.0, medium(words, 21.0, color)),
            spring(),
            end,
        ])
    });
    let mut list = El::new(Node {
        width: percent(100),
        height: px(FRIEND_ROWS as f32 * 52.0),
        flex_direction: FlexDirection::Column,
        ..default()
    })
    .fill(EMPTY.with_alpha(0.35));
    list = if all.is_empty() { list.kids([space(12.0), medium(empty, 24.0, CREAM).wrap(780.0).inset()]) } else { list.kids(shown) };
    let first = v.menu.scroll;
    let count = match all.len() {
        0 => String::new(),
        n if n <= FRIEND_ROWS => "Choose somebody to see what you can do".into(),
        n => format!("{} to {} of {n}", first + 1, (first + FRIEND_ROWS).min(n)),
    };
    [list, medium(count, 20.0, DIM).inset()]
}

/// The player's own code, to give away.
fn own_code(v: &View, rows: Rows) -> Vec<El> {
    let Some(code) = v.friends.code() else {
        return vec![medium("The key that says who you are is missing, so there are no friends.", 21.0, PINK).wrap(430.0).inset()];
    };
    vec![
        medium("Your friend code", 20.0, DIM).inset(),
        bold(code.to_string(), 20.0, ACCENT).inset(),
        rows.button(Id::CopyCode, "Copy my code", 30.0),
    ]
}

fn friends(v: &View, rows: Rows) -> Vec<El> {
    let all = v.friends.entries(v.session);
    let (state, ink) = match &v.friends.state {
        _ if v.settings.server.is_empty() => ("Friends meet on a server. Choose one under Multiplayer.", DIM),
        Contact::Off | Contact::Looking => ("Looking for the server...", DIM),
        Contact::On if v.settings.hidden => ("You appear offline", ACCENT),
        Contact::On => ("Your friends can see you", DIM),
        Contact::Out(why) => (&**why, PINK),
    };
    let mut title = line(16.0).kids([bold("Your friends", 34.0, CREAM), spring(), medium(format!("{} here", v.friends.count_here()), 20.0, DIM)]);
    title.node.padding = UiRect::axes(px(16), px(0));
    let list = panel(930.0).kids([title]).kids(people(v, rows, &all, "Nobody yet. Give your code to a friend, or add them with theirs."));
    let blocked = v.friends.blocked().len();
    let side = panel(490.0)
        .kids([rows.button(Id::AddFriend, "Add a friend", 40.0), space(6.0)])
        .kids(own_code(v, rows))
        .kids([space(6.0), rows.wide_stepper(Id::Hidden, "Appear offline", 80.0, [bold(on_off(v.settings.hidden), 27.0, rows.ink(Id::Hidden, CREAM))])])
        .kids((blocked > 0).then(|| rows.button(Id::OpenBlocked, &format!("Blocked players ({blocked})"), 26.0)))
        .kids([answer(v).wrap(430.0).inset(), spring(), medium(state, 20.0, ink).wrap(430.0).inset(), rows.button(Id::Back, "Back", 30.0)]);
    let mut both = line(22.0).kids([list, side]);
    both.node.align_items = AlignItems::Stretch;
    vec![heading("FRIENDS"), both]
}

fn blocked(v: &View, rows: Rows) -> Vec<El> {
    let all = v.friends.blocked();
    vec![
        heading("BLOCKED"),
        panel(930.0).kids(people(v, rows, &all, "Nobody is blocked.")).kids([
            medium("They don't know. To them it looks as if you were never here.", 20.0, DIM).inset(),
            space(8.0),
            rows.button(Id::Back, "Back", 30.0),
        ]),
    ]
}

fn add_friend(v: &View, rows: Rows) -> Vec<El> {
    let note = "They get your question the next time they play, and are your friend once they say yes. \
                You can also choose somebody in a lobby or on the results.";
    let mut both = line(22.0).kids([
        panel(930.0).kids([
            rows.field(Id::FriendCode, "Their code", &v.menu.friend_code, &format!("Type it, or press {} {}", key("Ctrl"), key("V")), 620.0),
            rows.button(Id::Paste, "Paste", 30.0),
            answer(v).wrap(860.0).inset(),
            space(4.0),
            if v.menu.friend_code.is_empty() { rows.waiting("Ask", 46.0) } else { rows.button(Id::AskCode, "Ask", 46.0) },
            medium(note, 20.0, DIM).wrap(860.0).inset(),
            spring(),
            rows.button(Id::Back, "Back", 30.0),
        ]),
        panel(490.0).kids(own_code(v, rows)).kids([medium("Whoever has it can ask you, and no more than that.", 20.0, DIM).wrap(430.0).inset()]),
    ]);
    both.node.align_items = AlignItems::Stretch;
    vec![heading("ADD A FRIEND"), both]
}

/// What can be done with one person right now, and nothing else.
fn person(v: &View, rows: Rows) -> Vec<El> {
    let Some(who) = v.menu.someone() else { return vec![] };
    let f = v.friends;
    let name = called(&who.name);
    let room = v.session.room.as_ref();
    let bond = who.code.and_then(|c| f.bond(c));
    let spot = who.code.and_then(|c| f.spot(c));
    let friend = matches!(bond, Some(Bond::Friend { .. }));
    let relation = match bond {
        None if who.code.is_none() => "This player hasn't shown who they are, so you can't ask or block them.",
        None | Some(Bond::Declined(..)) => "Not a friend of yours.",
        Some(Bond::Friend { .. }) if spot.is_some() || who.seat.is_some() => "Your friend.",
        Some(Bond::Friend { .. }) => "Your friend, but not here right now.",
        Some(Bond::Asked(_)) => "You asked. There is no answer yet.",
        Some(Bond::Wants(_)) => "Wants to be friends with you.",
        Some(Bond::Blocked) => "Blocked. They can't see, ask or invite you, and you don't hear them.",
    };
    let mut lead = line(14.0).kids([medium(relation, 24.0, CREAM)]);
    lead.node.padding = UiRect::axes(px(16), px(0));
    let mut all = panel(800.0).kids([lead]);
    let small = |text: String| medium(text, 20.0, DIM).inset();
    if let Some(code) = who.code {
        let label = if friend { spot.map_or(String::new(), |s| format!("{}   ", place_of(v, s))) } else { String::new() };
        all = all.kids([small(format!("{label}{}", short(code)))]);
    }
    all = all.kids([space(8.0)]);
    let seat = who.seat.and_then(|s| room?.players.iter().find(|p| p.id == s && p.name == who.name));
    // What is wanted most often, and in a hurry, is on top.
    if let Some(p) = seat.filter(|_| bond != Some(&Bond::Blocked)) {
        let tuned = v.voice.tuned(p.id);
        let note = match (tuned.muted, who.code.is_some()) {
            (false, _) => "Their voice and what they write. Nobody is told.",
            (true, true) => "You don't hear or read them, here and in any other lobby.",
            (true, false) => "You don't hear or read them in this lobby.",
        };
        all = all.kids([rows.button(Id::Mute, if tuned.muted { "Hear them again" } else { "Mute" }, 46.0), small(note.into())]);
        if v.settings.voice && v.session.house.voice {
            let volume = if tuned.muted { "Muted".into() } else { percents(tuned.volume) };
            all = all.kids([rows.choice(Id::Person(p.id), "Their voice", &volume)]);
        }
    }
    let sure = |id: Id, first: &str, then: &str, size: f32| rows.button(id, if v.menu.sure == Some(id) { then } else { first }, size);

    let invitation = who.code.and_then(|c| f.invitation(c));
    if let Some(i) = invitation {
        all = all.kids([
            if f.is_taking() { rows.waiting("On the way...", 46.0) } else { rows.button(Id::TakeInvitation, "Take the invitation", 46.0) },
            small(format!("To {}{}", i.invitation.lobby, if i.invitation.locked { ". It asks for its password" } else { "" })),
        ]);
    }
    if let (true, Some(spot), Some(r)) = (friend, spot, room) {
        let together = matches!(spot, protocol::Spot::Room { code, .. } if *code == r.code);
        if !together {
            all = all.kids(if v.settings.hidden {
                vec![rows.waiting("Invite to this lobby", 46.0), small("Not while you appear offline".into())]
            } else if who.code.is_some_and(|c| f.is_invited(c)) {
                vec![rows.waiting("Invited", 46.0), small("They have 5 minutes to come".into())]
            } else {
                let key = if r.locked && r.host == r.you { "They won't need the password" } else { "" };
                vec![rows.button(Id::Invite, "Invite to this lobby", 46.0), small(key.into())]
            });
        }
    }
    if let (true, Some(protocol::Spot::Room { code, playing, locked, players, seats, .. })) = (friend, spot)
        && room.is_none_or(|r| r.code != *code)
    {
        let full = players >= seats;
        let about = match (full, playing, locked) {
            (true, ..) => "It is full right now",
            (_, true, true) => "It asks for the password, and you join after this match",
            (_, true, false) => "They are in a match. You join after it",
            (_, _, true) => "It asks for the password",
            _ => "",
        };
        all = all.kids([
            if full { rows.waiting("Join them", 46.0) } else { sure(Id::Follow, "Join them", "Leave this lobby and join them?", 46.0) },
            small(format!("{players} of {seats} players.  {about}")),
        ]);
    }
    all = match bond {
        Some(Bond::Wants(_)) => all.kids([rows.button(Id::SayYes, "Yes, be friends", 46.0), rows.button(Id::SayNo, "No", 36.0)]),
        None | Some(Bond::Declined(..)) if who.code.is_some() => all.kids([rows.button(Id::Ask, "Ask to be friends", 46.0)]),
        _ => all,
    };
    let hosts = seat.is_some() && room.is_some_and(|r| r.you == r.host);
    all = all.kids([answer(v).wrap(740.0).inset()]);
    if hosts {
        all = all.kids([
            sure(Id::MakeHost, "Make them the host", "Really? You are not the host then", 30.0),
            sure(Id::LetGo, "Remove from the lobby", "Really? They can't come back for half an hour", 30.0),
        ]);
    }
    all = match bond {
        Some(Bond::Friend { .. }) => all.kids([sure(Id::Remove, "Remove from my friends", "Really remove them?", 30.0)]),
        Some(Bond::Asked(_)) => all.kids([rows.button(Id::TakeBack, "Take the question back", 30.0)]),
        _ => all,
    };
    if bond == Some(&Bond::Blocked) {
        all = all.kids([rows.button(Id::Unblock, "Undo the block", 46.0)]);
    } else if who.code.is_some() {
        all = all.kids([sure(Id::Block, "Block", "Really block them?", 30.0)]);
    }
    if let Some(p) = seat.filter(|p| v.session.house.reports && !p.bot) {
        all = all.kids([if v.session.reported.contains(&p.id) {
            let mut done = rows.waiting("Reported", 30.0).kids([medium("Thank you. Muting them is up to you", 20.0, DIM)]);
            done.node.column_gap = px(14);
            done
        } else {
            rows.button(Id::Report, "Report", 30.0)
        }]);
    }
    if who.seat.is_some() && v.session.house.reports {
        all = all.kids(v.session.error.as_ref().map(|why| medium(why, 21.0, PINK).wrap(740.0).inset()));
    }
    all = all.kids([rows.button(Id::Back, "Back", 30.0)]);
    vec![bold(name, if name.chars().count() > 14 { 64.0 } else { 88.0 }, CREAM).shadow(5.0), all]
}

/// What for, and what is sent then.
fn report(v: &View, rows: Rows) -> Vec<El> {
    let Some(who) = v.menu.someone() else { return vec![] };
    let name = called(&who.name);
    let note = "This tells whoever runs the server. They get both your names and friend codes, the name of the lobby and the \
                last 10 lines of its chat. Voice is never recorded. The other player isn't told. It is deleted after 90 days.";
    vec![
        heading("REPORT"),
        panel(800.0)
            .kids([medium(format!("What did {name} do?"), 24.0, CREAM).inset(), space(4.0)])
            .kids(protocol::Why::ALL.map(|why| rows.button(Id::ReportFor(why), why.name(), 38.0)))
            .kids([space(4.0), medium(note, 20.0, DIM).wrap(740.0).inset(), rows.button(Id::Back, "Back", 30.0)]),
    ]
}

// --------------------------------------------------------------- Settings

/// What goes on while an update downloads, more or less. The next one every few percent.
const PACKING: [&str; 13] = [
    "Pumping up the giant pink ball",
    "Teaching traffic to signal. It isn't listening",
    "Tuning the engines, and then the songs",
    "Asking the bus to stay in its lane",
    "Polishing dents back in",
    "Raking the sand traps",
    "Untangling the conveyor belts",
    "Negotiating with the police about the last round",
    "Looking for the hole. It was here yesterday",
    "Convincing the Putter that it is a motorcycle",
    "Hiding the evidence from the parking lot",
    "Putting the ramps back where they landed",
    "Folding everybody into the car",
];

/// A newer version of the game: what it brings, how far along it is, and what went wrong.
fn update(v: &View, rows: Rows) -> Vec<El> {
    const WIDTH: f32 = 860.0;
    let lead = |text: String| bold(text, 32.0, CREAM).inset();
    let note = |text: &str| medium(text, 22.0, CREAM).wrap(WIDTH - 60.0).inset();
    let have = || format!("You have {}.", v.updates.now());
    let page = rows.button(Id::OpenPage, "Open the download page", 36.0);
    let body = panel(WIDTH);
    let body = match &v.updates.step {
        Step::Nothing => body.kids([
            lead("There is nothing newer yet".into()),
            note(&format!("{} It is the newest that is out.", have())),
            space(10.0),
        ]),
        Step::Looking => body.kids([lead("Looking for a newer version...".into()), note(&have()), space(10.0)]),
        Step::Out(offer) => {
            let mut body = body.kids([lead(format!("Zoomer {} is out", offer.version)), note(&have()), space(8.0)]);
            if !offer.news.is_empty() {
                let lines = offer.news.lines().map(|l| medium(l, 21.0, CREAM).wrap(WIDTH - 90.0).inset());
                let mut news = column(2.0).kids([medium("What is new", 18.0, DIM).inset()]).kids(lines);
                news.node.padding = UiRect::vertical(px(8));
                body = body.kids([news.fill(EMPTY.with_alpha(0.45)), space(8.0)]);
            }
            match offer.by_hand {
                None => body.kids([
                    note(&format!("{} MB to download. Then the game starts again by itself. Everything of yours stays.", offer.size.div_ceil(1_000_000))),
                    space(6.0),
                    rows.button(Id::TakeUpdate, "Update now", 40.0),
                ]),
                Some(why) => body.kids([note(why), space(6.0)]).kids((!offer.is_to_move()).then_some(page)),
            }
            .kids([rows.button(Id::NotNow, "Not now", 30.0)])
        }
        Step::Getting(version, percent) => {
            let bar = El::new(Node { height: px(16), margin: UiRect::axes(px(16), px(8)), ..default() }).fill(EMPTY).kids([
                El::new(Node { width: percent_of(*percent), height: percent_of(100), ..default() }).fill(ACCENT),
            ]);
            let word = match PACKING.get(usize::from(*percent) * PACKING.len() / 100) {
                Some(joke) => format!("{percent}%  {joke}"),
                None => "Unpacking it, and checking that it is really ours".into(),
            };
            body.kids([
                lead(format!("Getting Zoomer {version}")),
                bar,
                note(&word),
                medium("You can go back and play. It goes on meanwhile.", 20.0, DIM).inset(),
                space(6.0),
                rows.button(Id::Back, "Back", 36.0),
                rows.button(Id::StopUpdate, "Stop", 30.0),
            ])
        }
        Step::Ready(version) => body.kids([
            lead(format!("Zoomer {version} is ready")),
            note("The game closes now and comes back as the new one."),
            space(6.0),
            rows.button(Id::TakeUpdate, "Start it now", 40.0),
        ]),
        Step::Failed(why) => body.kids([
            lead("That didn't work".into()),
            note(why),
            note(&format!("Nothing has changed. {}", have())),
            space(6.0),
            rows.button(Id::OpenUpdate, "Try again", 36.0),
            page,
        ]),
    };
    let back = !matches!(v.updates.step, Step::Out(_) | Step::Getting(..));
    vec![heading("UPDATE"), body.kids(back.then(|| rows.button(Id::Back, "Back", 30.0)))]
}

fn percent_of(share: u8) -> Val {
    percent(f32::from(share))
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
            rows.choice(Id::BigBass, "Big bass from speakers", on_off(s.big_bass)),
            device(rows, Id::Speakers, "Play sound on", device_name(&v.voice.speakers, &s.speakers)),
            rows.choice(Id::DriversTalk, "Captions: drivers", on_off(s.drivers_talk)),
            rows.choice(Id::Commentator, "Captions: commentator", on_off(s.commentator)),
        ],
        Tab::Voice => voice(v, rows, knob),
        Tab::Video => vec![
            rows.choice(Id::Fullscreen, "Full screen", on_off(s.fullscreen)),
            rows.choice(Id::Vsync, "Vsync (no tearing)", on_off(s.vsync)),
            rows.choice(Id::Lighter, "Lighter picture, for slow computers", on_off(s.lighter)),
            rows.choice(Id::Quick, "Quicker response, from the next start", on_off(s.quick)),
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
            rows.choice(Id::AimLine, "Aiming line in golf", aim_line(v)),
            rows.choice(Id::Fps, "Show frames per second", on_off(s.fps)),
        ],
        Tab::Controls => controls(v, rows, knob),
        Tab::Buttons => super::keys::page(v, rows),
        Tab::Player => vec![
            rows.field(Id::Name, "Name", &s.player_name, "Player", 340.0),
            rows.field(Id::Plate, "License plate", &v.menu.plate, "", 240.0),
            rows.field(Id::Server, "Server address", &s.server, "none yet", 560.0),
            rows.choice(Id::Cards, "Cards and slots in the casino", on_off(s.cards)),
            rows.choice(
                Id::Shown,
                "You on the leaderboards",
                match s.shown {
                    Shown::Name => "With your name",
                    Shown::Hidden => "Name hidden",
                    Shown::Off => "Not at all",
                },
            ),
            medium(shown_note(s.shown), 20.0, DIM).inset(),
            rows.choice(Id::Hidden, "Appear offline to friends", on_off(s.hidden)),
            rows.choice(Id::Notices, "Notices about friends", on_off(s.friend_notices)),
            rows.choice(Id::Updates, "Look for newer versions", on_off(s.updates)),
        ],
    };
    let mut body = column(4.0).kids(body);
    // Every tab is as tall as the tallest, so the panel never jumps.
    body.node.min_height = px(500);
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

fn shown_note(shown: Shown) -> &'static str {
    match shown {
        Shown::Name => "Everyone can see your name, your results and a short number that is yours.",
        Shown::Hidden => "Everyone can see your results, but not whose they are.",
        Shown::Off => "Your results are taken down, and deleted after a week.",
    }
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
pub fn shorten(text: &str, most: usize) -> String {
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
        rows.choice(Id::VoiceEffects, "Voice effects", s.voice_effects.name()),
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
            format!("Hold {} to talk. Until then nothing is sent, though the microphone is on.", v.names.hint(Action::Talk))
        }
    });
    all.push(medium(help, 20.0, DIM).wrap(850.0).inset());
    all
}

fn controls(v: &View, rows: Rows, knob: impl Fn(Knob, &str) -> El) -> Vec<El> {
    let strong = v.wheel.rim != wheel::Rim::Other;
    let wheel = match (&v.wheel.device, &v.wheel.error) {
        (Some(name), None) if v.wheel.force_feedback && strong => format!("{name}, with force feedback"),
        (Some(name), None) if v.wheel.force_feedback => format!("{name}, with at most {:.0}% of the motor's power, to be safe", wheel::limiter::UNKNOWN_FORCE * 100.0),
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
    // With both plugged in there is so much to set that there is no room to explain it, or to say what they are.
    let both = v.wheel.device.is_some() && v.pad.is_some();
    let mut live = column(6.0).fill(INK.with_alpha(0.6)).kids([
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
    ]);
    if !both {
        // In one line: with a steering wheel there is no room for two.
        live = live.kids([line(12.0).kids([medium(wheel, 20.0, DIM).wrap(610.0), spring(), medium("", 20.0, CREAM).spot(Spot::Live(Live::Buttons))])]);
    }
    live.node.padding = UiRect::axes(px(16), px(8));
    let mut all = if v.wheel.device.is_some() {
        vec![
            knob(Knob::WheelStrength, "Wheel strength"),
            knob(Knob::WheelCentering, "Return to center"),
            knob(Knob::WheelRange, "Turn for full steering"),
            rows.choice(Id::SwapPedals, "Swap gas and brake", on_off(v.settings.swap_pedals)),
        ]
    } else {
        vec![medium("Plug in a steering wheel, and its strength, how far it turns and its pedals are set here.", 20.0, DIM).inset()]
    };
    all.extend([
        knob(Knob::Vibration, "Controller vibration"),
        knob(Knob::LookSpeed, "Look around speed"),
    ]);
    if v.pad.is_some() {
        let what = if crate::input::looks_left(v.settings) { "Left stick on bikes" } else { "Right stick on bikes" };
        all.push(rows.choice(Id::RiderStick, what, if v.settings.rider_stick { "Moves the rider" } else { "Looks around" }));
    }
    all.extend([
        gearbox(v.settings, rows),
        rows.choice(Id::Handling, "Steering and stability", match v.settings.handling {
            Help::Relaxed => "Relaxed",
            Help::Normal => "Normal",
            Help::Sim => "Sim",
        }),
    ]);
    if !both {
        all.push(medium(
            match v.settings.handling {
                Help::Relaxed if v.rides => "You never fall by yourself. Counts once the bike stands.",
                Help::Normal if v.rides => "You fall if you overdo it. Counts once the bike stands.",
                Help::Sim if v.rides => "You fall at the first mistake. Counts once the bike stands.",
                Help::Relaxed => "Slides come slowly and are easy to catch, and the wheels hardly spin.",
                Help::Normal => "The car helps a little to hold a slide. It can still spin.",
                Help::Sim => "Only tires and weight. For a steering wheel and quick hands.",
            },
            20.0,
            DIM,
        )
        .inset());
    }
    all.extend([space(4.0), live]);
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::Board;

    /// Everything written on a page.
    fn text(page: Page, menu: &Menu, settings: &Settings, session: &Session) -> String {
        let wheel = Telemetry::default();
        let voice = Voice::default();
        let labels = Default::default();
        let names = Names { labels: &labels, settings, style: default(), rim: default(), device: default() };
        let (boards, friends) = (Boards::default(), Friends::default());
        let v = View { page, menu, settings, session, boards: &boards, friends: &friends, updates: &Updates::begin(None, false).unwrap(), watching: false, meets: false, rides: false, keeps: None, sheet: None, run: None, voice: &voice, draft: "", read: 0, wheel: &wheel, pad: None, names };
        build(&v).all_text()
    }

    #[test]
    fn passwords_are_not_shown() {
        let mut menu = Menu::new(false, true);
        menu.password = "ü secret".into();
        menu.board = Some(Board { field: Id::Password, next: Id::Unlock, capitals: false });
        for page in [Page::Locked, Page::NewLobby, Page::Board] {
            let all = text(page, &menu, &Settings::default(), &Session::default());
            assert!(all.contains("********|") && !all.contains("secret"), "{all}");
        }
        menu.reveal = true;
        assert!(text(Page::Locked, &menu, &Settings::default(), &Session::default()).contains("ü secret|"));
    }
}
