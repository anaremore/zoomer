//! Party Night on the screen: the standings after an event, the cards with silly rules, and the
//! ceremony at the end. What is played, what it is worth and who picks is up to the server.

use bevy::prelude::*;
use protocol::{Event, NOBODY, Night, Rule, Silly, Stage, total};
use sim::Road;

use super::{
    Id,
    events::{event_name, still},
    pages::{View, heading, player_color, print, tag, what_next},
    ui::{El, INK, Rows, bold, column, dot, line, medium, panel, space, spring},
};
use crate::{
    hud::{ACCENT, CREAM, DIM, EMPTY, PANEL, PINK},
    net::{Player, Room},
    podium,
};

const TURQUOISE: u32 = 0x22D3C5;
/// As wide as all of a page.
const WIDE: f32 = 1430.0;

/// Slices of five courses side by side, as nobody knows yet which ones it will be.
pub fn collage(width: f32, height: f32) -> El {
    const ROADS: [Road; 5] = [Road::PuttPalace, Road::CutUp, Road::QuarryDrop, Road::BeachBoulevard, Road::MidnightSpiral];
    let slice = width / ROADS.len() as f32;
    // The pictures are this much wider than high.
    let whole = height * 278.0 / 122.0;
    line(0.0).kids(ROADS.into_iter().enumerate().map(|(i, road)| {
        let mut picture = still(road, whole, height);
        (picture.node.position_type, picture.node.left) = (PositionType::Absolute, px((slice - whole) / 2.0));
        let edge = UiRect::left(px(if i == 0 { 0.0 } else { 3.0 }));
        El::new(Node { width: px(slice), height: px(height), flex_shrink: 0.0, overflow: Overflow::clip(), border: edge, ..default() }).edge(PANEL).kids([picture])
    }))
}

/// What an event is called when it is part of an evening, and shorter than usual.
pub fn part_name(event: Event) -> String {
    match Road::from_index(event.road) {
        Road::PuttPalace => "Three holes of Putt Palace".into(),
        Road::Downhill => event_name(event),
        Road::CutUp => format!("Cut Up, {} minutes", protocol::PARTY_CUT_UP / 60 / sim::TICK_RATE),
        _ => event_name(event),
    }
}

/// Which one it is, such as "Event 2 of 5".
pub fn number(night: &Night) -> String {
    let what = if night.is_downhill() { "Round" } else { "Event" };
    format!("{what} {} of {}", (night.event + 1).min(night.events), night.events)
}

/// All the events. Those that are over are dim, and the one that is on or comes next is lit.
fn evening(night: &Night, room: &Room) -> El {
    let count = usize::from(night.events);
    let wide = (WIDE - (count as f32 - 1.0) * 10.0) / count as f32;
    let mut all = line(10.0).kids(night.plan[..count].iter().enumerate().map(|(i, event)| {
        let (over, now) = (i < usize::from(night.event), i == usize::from(night.event));
        let ink = if now { ACCENT } else if over { DIM } else { CREAM };
        let (width, height) = (wide - 8.0, 74.0);
        // A strip out of the middle of the picture.
        let whole = width * 122.0 / 278.0;
        let mut inside = still(Road::from_index(event.road), width, whole);
        (inside.node.position_type, inside.node.top) = (PositionType::Absolute, px((height - whole) * 0.6));
        let mut picture = El::new(Node { width: px(width), height: px(height), flex_shrink: 0.0, overflow: Overflow::clip(), ..default() }).kids([inside]);
        if over {
            // Whoever won it.
            let best = room.players.iter().map(|p| p.points[i]).max().filter(|n| *n > 0);
            let won = room.players.iter().filter(|p| Some(p.points[i]) == best).map(|p| line(8.0).kids([dot(18.0, player_color(p.color)), bold(short(&p.name), 20.0, CREAM)]));
            let mut won = line(14.0).kids(won);
            (won.node.width, won.node.height, won.node.justify_content) = (percent(100), percent(100), JustifyContent::Center);
            picture = picture.kids([won.fill(PANEL.with_alpha(0.62))]);
        }
        let mut name = line(8.0).kids([bold((i + 1).to_string(), 20.0, ink), medium(if night.is_downhill() { hill_name(i, count) } else { event_name(*event) }, 17.0, ink)]);
        (name.node.height, name.node.padding) = (px(32), UiRect::axes(px(10), px(0)));
        let mut el = column(0.0).fill(PANEL.with_alpha(0.95)).edge(if now { ACCENT } else { Color::NONE }).kids([picture, name]);
        (el.node.width, el.node.border, el.node.flex_shrink) = (px(wide), UiRect::all(px(4)), 0.0);
        el
    }));
    all.node.width = px(WIDE);
    all
}

fn hill_name(round: usize, count: usize) -> String {
    if round + 1 == count { "Double points".into() } else { "Another twist".into() }
}

fn wide_cell(width: f32, el: El) -> El {
    El::new(Node { width: px(width), flex_shrink: 0.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).kids([el])
}

/// Enough of a name to know who it is.
fn short(name: &str) -> String {
    if name.chars().count() > 12 { name.chars().take(10).chain("...".chars()).collect() } else { name.into() }
}

/// Somebody with a dot, in letters that always fit.
fn who(p: &Player, you: bool, width: f32, ink: Color) -> El {
    let count = p.name.chars().count();
    let size = match count {
        ..=9 => 30.0,
        10..=12 => 24.0,
        _ => 17.0,
    };
    El::new(Node { width: px(width), flex_shrink: 0.0, align_items: AlignItems::Center, column_gap: px(11), overflow: Overflow::clip(), ..default() })
        .kids([dot(24.0, player_color(p.color)), bold(&p.name, size, ink)])
        .kids(you.then(|| tag("YOU", CREAM, INK)))
        .kids(p.bot.then(|| tag("BOT", DIM, INK)))
}

/// Everybody by their points. `events` says for how many events there is a column.
fn table(room: &Room, events: std::ops::Range<usize>, name: f32, high: f32) -> Vec<El> {
    let all = room.standings();
    let row = |height: f32| {
        El::new(Node { width: percent(100), height: px(height), padding: UiRect::axes(px(16), px(0)), align_items: AlignItems::Center, column_gap: px(8), flex_shrink: 0.0, ..default() })
    };
    let latest = events.end.checked_sub(1);
    let head = row(32.0)
        .kids([wide_cell(34.0, medium("", 18.0, DIM)), wide_cell(name, medium("", 18.0, DIM)), spring()])
        .kids(events.clone().map(|i| wide_cell(50.0, bold((i + 1).to_string(), 19.0, if Some(i) == latest { ACCENT } else { DIM }))))
        .kids([wide_cell(84.0, medium("Points", 19.0, DIM))]);
    let rows = all.iter().map(|(place, p)| {
        let first = *place == 0 && total(&p.points) > 0;
        let ink = if p.connected { CREAM } else { DIM };
        let points = events.clone().map(|i| {
            let new = Some(i) == latest;
            let text = if new { format!("+{}", p.points[i]) } else { p.points[i].to_string() };
            wide_cell(50.0, if new { bold(text, 26.0, ACCENT) } else { medium(text, 22.0, DIM) })
        });
        row(high)
            .fill(EMPTY.with_alpha(if first { 0.95 } else { 0.45 }))
            .kids([wide_cell(34.0, bold((place + 1).to_string(), 32.0, if first { ACCENT } else { ink })), who(p, p.id == room.you, name, ink), spring()])
            .kids(points)
            .kids([wide_cell(84.0, bold(total(&p.points).to_string(), 40.0, if first { ACCENT } else { ink }))])
    });
    std::iter::once(head).chain(rows).collect()
}

fn name_of(room: &Room, id: u8) -> Option<&Player> {
    room.players.iter().find(|p| p.id == id)
}

/// How long until it goes on.
fn clock(v: &View, text: &str) -> El {
    let left = v.session.night_left.unwrap_or(0.0).ceil();
    line(12.0).kids([medium(text, 23.0, DIM), wide_cell(54.0, bold(format!("{left:.0}"), 44.0, ACCENT))])
}

/// Names shout, but only as loud as there is room for.
fn title(text: String) -> El {
    let size = match text.chars().count() {
        ..=18 => 88.0,
        19..=26 => 68.0,
        _ => 52.0,
    };
    let mut el = heading(&text.to_uppercase());
    if let Some(words) = &mut el.words {
        words.size = size;
    }
    el
}

fn leave(v: &View, rows: Rows) -> El {
    let mut el = rows.button(Id::Leave, match v.menu.sure == Some(Id::Leave) {
        true => "Really leave?",
        false if v.session.alone => "Give up",
        false => "Leave the room",
    }, 24.0);
    el.node.width = px(230);
    if rows.focused(Id::Leave) { el } else { el.fill(EMPTY.with_alpha(0.55)) }
}

/// What comes next, in a strip under the cards.
fn next_strip(v: &View, night: &Night, text: &str, rows: Rows) -> El {
    let Some(event) = night.next() else { return El::new(default()) };
    let number = format!("{}{}", number(night), if night.is_last() { ", with double points" } else { "" });
    panel(WIDE).kids([line(18.0).kids([
        still(Road::from_index(event.road), 168.0, 74.0),
        column(-2.0).kids([medium(number, 20.0, DIM), bold(part_name(event), 32.0, CREAM)]),
        spring(),
        clock(v, text),
        leave(v, rows),
    ])])
}

/// Between two events.
pub fn page(v: &View, room: &Room, rows: Rows) -> Vec<El> {
    let Some(night) = &room.night else { return vec![] };
    match night.stage {
        Stage::Picking { picker, offers, .. } => picking(v, room, night, picker, offers, rows),
        Stage::Reveal { silly, .. } if night.is_downhill() => draw(v, room, night, silly, rows),
        Stage::Reveal { silly, by, .. } => reveal(v, room, night, silly, by, rows),
        // `Playing` only lasts a moment here.
        Stage::Standings { .. } | Stage::Playing | Stage::Over => standings(v, room, night, rows),
    }
}

fn standings(v: &View, room: &Room, night: &Night, rows: Rows) -> Vec<El> {
    let played = usize::from(night.event.min(night.events));
    let all = room.standings();
    let first: Vec<&Player> = all.iter().filter(|s| s.0 == 0).map(|s| s.1).collect();
    let text = match first[..] {
        [p] if p.id == room.you => "You are in the lead".into(),
        [p] => format!("{} leads", p.name),
        _ => "It is a tie at the top".into(),
    };
    let left = panel(860.0).kids(table(room, 0..played, 330.0, 70.0));
    let me = room.players.iter().find(|p| p.id == room.you);
    let people = || room.players.iter().filter(|p| !p.bot && p.connected && !p.away);
    let ready = people().filter(|p| p.ready).count();
    let mut right = panel(WIDE - 860.0 - 22.0);
    if let Some(event) = night.next() {
        right = right.kids([
            medium(if night.is_last() { "Next is the last one, with double points" } else { "Next" }, 21.0, if night.is_last() { ACCENT } else { DIM }).inset(),
            bold(if night.is_downhill() { number(night) } else { part_name(event) }, 30.0, CREAM).inset(),
            medium(if night.is_downhill() { "The same hill, but with a new twist, and everybody gets something else to roll down in." } else { "Whoever is last picks a silly rule for it." }, 21.0, DIM).wrap(500.0).inset(),
        ]);
    }
    let on = match me.is_some_and(|p| p.ready) {
        true if people().count() > 1 => rows.button(Id::Ready, &format!("Waiting for the others, {ready} of {}", people().count()), 25.0),
        true => rows.waiting("On we go", 38.0),
        false => rows.button(Id::Ready, "Go on", 46.0),
    };
    let mut last = line(12.0).kids([leave(v, rows), spring(), clock(v, "Goes on in")]);
    last.node.width = percent(100);
    right = right.kids([spring(), on, space(4.0), last]);
    let mut both = line(22.0).kids([left, right]);
    both.node.align_items = AlignItems::Stretch;
    vec![title(text), evening(night, room), both]
}

/// One rule as a card. It can be chosen if `id` is there.
fn card(rule: Rule, id: Option<Id>, rows: Rows) -> El {
    let lit = id.is_some_and(|id| rows.focused(id));
    let ink = |normal: Color| if lit { INK } else { normal };
    let mut picture = El::new(Node { width: percent(100), height: px(176), justify_content: JustifyContent::Center, align_items: AlignItems::Center, flex_shrink: 0.0, ..default() });
    picture = picture.fill(print(0x4A3D66)).kids([emblem(rule, 1.0)]);
    if rule.is_for_leader() {
        let mut only = tag("ONLY THE LEADER", PINK, CREAM);
        (only.node.position_type, only.node.left, only.node.top) = (PositionType::Absolute, px(10), px(10));
        picture = picture.kids([only]);
    }
    let mut words = column(2.0).kids([bold(rule.name(), 40.0, ink(CREAM)), medium(rule.text(), 25.0, ink(DIM)).wrap(410.0)]);
    (words.node.padding, words.node.height) = (UiRect::axes(px(18), px(10)), px(150));
    let mut el = column(0.0).kids([picture, words]).fill(if lit { ACCENT } else { PANEL.with_alpha(0.975) }).edge(if lit { ACCENT } else { EMPTY });
    (el.node.width, el.node.border, el.node.flex_shrink) = (px((WIDE - 2.0 * 20.0) / 3.0), UiRect::all(px(5)), 0.0);
    if let Some(id) = id { el.spot(super::ui::Spot::Item(id)) } else { el }
}

fn picking(v: &View, room: &Room, night: &Night, picker: u8, offers: [Option<Rule>; protocol::OFFERS], rows: Rows) -> Vec<El> {
    let mine = picker == room.you;
    let name = name_of(room, picker).map_or("Somebody", |p| &p.name);
    let cards = offers.iter().enumerate().filter_map(|(i, r)| Some(card((*r)?, mine.then_some(Id::Rule(i as u8)), rows)));
    let mut strip = line(0.0).fill(PANEL).kids([medium(
        if mine { "You are last, so the next event is played by your rule." } else { "Whoever is last picks a silly rule for everybody." },
        24.0,
        CREAM,
    )]);
    (strip.node.padding, strip.node.align_self) = (UiRect::axes(px(16), px(2)), AlignSelf::Start);
    vec![
        title(if mine { "Pick a rule!".into() } else { format!("{name} picks") }),
        strip,
        space(4.0),
        line(20.0).kids(cards),
        space(4.0),
        next_strip(v, night, if mine { "Or luck picks in" } else { "Time left" }, rows),
    ]
}

fn reveal(v: &View, room: &Room, night: &Night, silly: Silly, by: u8, rows: Rows) -> Vec<El> {
    let whose = match name_of(room, by) {
        _ if by == NOBODY => "Time ran out, so luck picked it".into(),
        Some(p) if p.id == room.you => "You picked it".into(),
        Some(p) => format!("{} picked it", p.name),
        None => "Somebody picked it and left".into(),
    };
    let mut picture = El::new(Node { width: px(560), height: px(290), justify_content: JustifyContent::Center, align_items: AlignItems::Center, flex_shrink: 0.0, ..default() });
    picture = picture.fill(print(0x4A3D66)).kids([emblem(silly.rule, 1.7)]);
    let mut words = column(6.0).kids([bold(silly.rule.text(), 40.0, CREAM).wrap(760.0)]);
    if silly.rule.is_for_leader()
        && let Some(p) = name_of(room, silly.leader)
    {
        let text = if p.id == room.you { "That is you. Good luck!".into() } else { format!("That is {}", p.name) };
        words = words.kids([line(12.0).kids([dot(26.0, player_color(p.color)), bold(text, 32.0, ACCENT)])]);
    }
    words = words.kids([space(8.0), medium(whose, 24.0, DIM)]);
    let mut all = panel(WIDE).kids([line(34.0).kids([picture, words])]);
    all.node.padding = UiRect::all(px(18));
    vec![title(silly.rule.name().into()), all, space(4.0), next_strip(v, night, "Starts in", rows)]
}

/// Down the hill nobody picks: what the round is like, and what everybody has to get down in.
fn draw(v: &View, room: &Room, night: &Night, silly: Silly, rows: Rows) -> Vec<El> {
    let mut picture = El::new(Node { width: px(500), height: px(230), justify_content: JustifyContent::Center, align_items: AlignItems::Center, flex_shrink: 0.0, ..default() });
    picture = picture.fill(print(0x4A3D66)).kids([emblem(silly.rule, 1.45)]);
    let words = column(6.0).kids([bold(silly.rule.text(), 38.0, CREAM).wrap(800.0), space(6.0), medium("No engines. Everybody who gets down has points, and whoever is first has more.", 23.0, DIM).wrap(800.0)]);
    let mut top = panel(WIDE).kids([line(34.0).kids([picture, words])]);
    top.node.padding = UiRect::all(px(18));
    let players: Vec<&Player> = room.players.iter().filter(|p| p.connected).collect();
    let wide = (WIDE - 3.0 * 14.0) / 4.0;
    let mut lots = line(14.0).kids(players.into_iter().map(|p| {
        let mine = p.id == room.you;
        let what = p.car.spec().name;
        let mut el = column(2.0).fill(PANEL.with_alpha(0.975)).edge(if mine { ACCENT } else { EMPTY }).kids([
            who(p, mine, wide - 50.0, if mine { CREAM } else { DIM }),
            bold(what, if what.chars().count() > 14 { 28.0 } else { 36.0 }, if mine { ACCENT } else { CREAM }),
        ]);
        (el.node.width, el.node.border, el.node.padding, el.node.flex_shrink) = (px(wide), UiRect::all(px(4)), UiRect::axes(px(18), px(10)), 0.0);
        el
    }));
    lots.node.width = px(WIDE);
    vec![title(silly.rule.name().into()), top, lots, space(2.0), next_strip(v, night, "Starts in", rows)]
}

/// The end of the evening.
pub fn ceremony(v: &View, room: &Room, rows: Rows) -> Vec<El> {
    let all = room.standings();
    let hill = room.night.is_some_and(|n| n.is_downhill());
    let first: Vec<&Player> = all.iter().filter(|s| s.0 == 0 && total(&s.1.points) > 0).map(|s| s.1).collect();
    let text = match first[..] {
        [] if hill => "Nobody got down".into(),
        [] => "The party is over".into(),
        [p] if p.id == room.you => if hill { "You win!" } else { "You win the night!" }.into(),
        [p] => format!("{} wins{}!", p.name, if hill { "" } else { " the night" }),
        [a, b] => format!("{} and {} win!", a.name, b.name),
        _ => "Everybody wins!".into(),
    };
    let mut picture = El::new(Node { width: px(podium::SIZE.0), height: px(podium::SIZE.1), flex_shrink: 0.0, ..default() });
    picture.podium = true;
    // What is on the player's own wheel of emotes, for all to see.
    let cheers = v.settings.emotes.iter().enumerate().map(|(i, choice)| {
        let id = Id::Cheer(i as u8);
        let mut el = rows.row(id, 40.0).kids([medium(choice.name(v.settings), 21.0, rows.ink(id, CREAM))]);
        (el.node.width, el.node.justify_content, el.node.padding) = (px((podium::SIZE.0 - 3.0 * 8.0) / 4.0), JustifyContent::Center, UiRect::ZERO);
        if rows.focused(id) { el } else { el.fill(PANEL.with_alpha(0.95)) }
    });
    let mut wheel = El::new(Node { width: px(podium::SIZE.0), flex_wrap: FlexWrap::Wrap, column_gap: px(8), row_gap: px(8), ..default() });
    wheel = wheel.kids(cheers);
    let left = column(10.0).kids([picture, wheel]);
    let side = WIDE - podium::SIZE.0 - 22.0;
    // The table alone wouldn't say why.
    let level = matches!(all[..], [(0, a), (place, b), ..] if place > 0 && total(&a.points) == total(&b.points));
    let why = level.then(|| medium("Level on points, so the latest event counts", 19.0, DIM).inset());
    let right = column(14.0).kids([panel(side).kids(table(room, 0..0, 300.0, 62.0)).kids(why), what_next(v, room, rows, side)]);
    let mut both = line(22.0).kids([left, right]);
    both.node.align_items = AlignItems::Start;
    vec![title(text), both]
}

// ----------------------------------------------------------------- Pictures

/// What a rule is about, from a few plain shapes. 300 by 150, times `k`.
fn emblem(rule: Rule, k: f32) -> El {
    let part = |x: f32, y: f32, w: f32, h: f32, round: f32, color: Color| {
        El::new(Node {
            position_type: PositionType::Absolute,
            left: px(x * k),
            top: px(y * k),
            width: px(w * k),
            height: px(h * k),
            border_radius: BorderRadius::all(px(round * k)),
            ..default()
        })
        .fill(color)
    };
    let ring = |x: f32, y: f32, size: f32, thick: f32, color: Color| {
        let mut el = part(x, y, size, size, size, Color::NONE).edge(color);
        el.node.border = UiRect::all(px(thick * k));
        el
    };
    let wheel = |x: f32, y: f32, size: f32| part(x, y, size, size, size, INK).kids([part(size * 0.3, size * 0.3, size * 0.4, size * 0.4, size, CREAM)]);
    let word = |x: f32, y: f32, text: &str, size: f32, color: Color| {
        let mut el = bold(text, size * k, color);
        (el.node.position_type, el.node.left, el.node.top) = (PositionType::Absolute, px(x * k), px(y * k));
        el
    };
    let glass = print(0x9FD8EA);
    let turquoise = print(TURQUOISE);
    // A small car from the side, 84 wide.
    let car = |x: f32, y: f32, color: Color| {
        vec![part(x + 18.0, y, 44.0, 26.0, 10.0, color), part(x + 24.0, y + 5.0, 32.0, 15.0, 5.0, glass), part(x, y + 18.0, 84.0, 24.0, 9.0, color), wheel(x + 10.0, y + 31.0, 22.0), wheel(x + 54.0, y + 31.0, 22.0)]
    };
    let mut all = vec![];
    match rule {
        Rule::Bus => {
            all.push(part(30.0, 28.0, 240.0, 88.0, 14.0, ACCENT));
            all.extend((0..5).map(|i| part(44.0 + 40.0 * i as f32, 42.0, 32.0, 30.0, 5.0, glass)));
            all.extend([part(30.0, 84.0, 240.0, 8.0, 0.0, PINK), part(244.0, 42.0, 20.0, 60.0, 4.0, glass), wheel(58.0, 96.0, 40.0), wheel(200.0, 96.0, 40.0)]);
        }
        Rule::Scooters => all.extend([
            wheel(82.0, 98.0, 38.0),
            wheel(184.0, 98.0, 38.0),
            part(82.0, 70.0, 66.0, 38.0, 18.0, turquoise),
            part(110.0, 96.0, 84.0, 14.0, 6.0, turquoise),
            part(180.0, 38.0, 16.0, 72.0, 8.0, turquoise),
            part(160.0, 32.0, 40.0, 10.0, 5.0, CREAM),
            part(78.0, 58.0, 66.0, 15.0, 7.0, PINK),
            part(194.0, 48.0, 14.0, 16.0, 7.0, ACCENT),
        ]),
        Rule::Carts => all.extend([
            part(74.0, 22.0, 152.0, 13.0, 6.0, CREAM),
            part(88.0, 32.0, 7.0, 58.0, 0.0, DIM),
            part(204.0, 32.0, 7.0, 58.0, 0.0, DIM),
            part(104.0, 62.0, 52.0, 32.0, 8.0, PINK),
            part(76.0, 84.0, 150.0, 30.0, 10.0, turquoise),
            wheel(88.0, 98.0, 34.0),
            wheel(180.0, 98.0, 34.0),
        ]),
        Rule::Ice => {
            all.extend([part(20.0, 92.0, 260.0, 40.0, 20.0, glass), part(48.0, 100.0, 88.0, 7.0, 4.0, CREAM), part(170.0, 114.0, 66.0, 6.0, 3.0, CREAM)]);
            all.extend(car(108.0, 42.0, PINK));
            all.extend([part(56.0, 58.0, 38.0, 6.0, 3.0, CREAM), part(40.0, 72.0, 54.0, 6.0, 3.0, CREAM)]);
        }
        Rule::RushHour => {
            for (x, y, color) in [(8.0, 14.0, turquoise), (106.0, 14.0, CREAM), (204.0, 14.0, ACCENT), (34.0, 80.0, ACCENT), (132.0, 80.0, PINK), (220.0, 80.0, turquoise)] {
                all.extend(car(x, y, color));
            }
        }
        Rule::MoonBall => {
            all.extend([part(158.0, 6.0, 128.0, 128.0, 64.0, print(0xE8DCC0))]);
            all.extend([(186.0, 28.0, 26.0), (232.0, 52.0, 34.0), (194.0, 80.0, 20.0), (236.0, 100.0, 16.0)].map(|(x, y, s)| part(x, y, s, s, s, print(0xC7B796))));
            all.extend([(20.0, 116.0, 7.0), (36.0, 92.0, 8.0), (56.0, 70.0, 9.0), (80.0, 52.0, 10.0)].map(|(x, y, s)| part(x, y, s, s, s, DIM)));
            all.extend([part(100.0, 22.0, 40.0, 40.0, 20.0, PINK), part(110.0, 29.0, 11.0, 11.0, 6.0, CREAM)]);
        }
        Rule::FullTank => {
            all.extend([part(40.0, 52.0, 220.0, 46.0, 10.0, INK), part(47.0, 59.0, 206.0, 32.0, 6.0, turquoise), part(260.0, 64.0, 10.0, 22.0, 4.0, INK)]);
            all.extend((0..3).map(|i| word(96.0 + 34.0 * i as f32, 26.0, "›", 78.0, INK)));
        }
        Rule::BumperCars => {
            all.extend(car(38.0, 62.0, PINK));
            all.extend(car(178.0, 62.0, turquoise));
            all.extend([part(126.0, 84.0, 14.0, 20.0, 7.0, INK), part(160.0, 84.0, 14.0, 20.0, 7.0, INK)]);
            all.push(word(134.0, 6.0, "!", 66.0, ACCENT));
        }
        Rule::NoBrakes => all.extend([
            part(142.0, 10.0, 14.0, 50.0, 4.0, DIM),
            part(110.0, 56.0, 78.0, 62.0, 10.0, CREAM),
            part(122.0, 68.0, 54.0, 7.0, 3.0, DIM),
            part(122.0, 83.0, 54.0, 7.0, 3.0, DIM),
            part(122.0, 98.0, 54.0, 7.0, 3.0, DIM),
            ring(82.0, 8.0, 134.0, 13.0, PINK),
            part(88.0, 68.0, 122.0, 13.0, 0.0, PINK),
        ]),
        Rule::Mirror | Rule::Mixed => all.extend([
            ring(92.0, 18.0, 114.0, 15.0, CREAM),
            part(104.0, 68.0, 90.0, 13.0, 4.0, CREAM),
            part(142.0, 74.0, 14.0, 48.0, 4.0, CREAM),
            part(134.0, 60.0, 30.0, 30.0, 15.0, ACCENT),
            word(34.0, 16.0, "›", 92.0, PINK),
            word(232.0, 16.0, "‹", 92.0, PINK),
        ]),
        Rule::IceCream => all.extend([
            part(60.0, 46.0, 178.0, 70.0, 12.0, CREAM),
            part(60.0, 92.0, 178.0, 12.0, 0.0, PINK),
            part(204.0, 56.0, 28.0, 28.0, 5.0, glass),
            part(88.0, 58.0, 78.0, 28.0, 5.0, INK),
            part(82.0, 52.0, 90.0, 9.0, 3.0, turquoise),
            part(120.0, 26.0, 16.0, 24.0, 3.0, ACCENT),
            part(108.0, 2.0, 40.0, 32.0, 16.0, PINK),
            wheel(84.0, 98.0, 34.0),
            wheel(186.0, 98.0, 34.0),
        ]),
        Rule::Fore => {
            all.extend([part(22.0, 122.0, 256.0, 9.0, 4.0, DIM), part(92.0, 2.0, 122.0, 122.0, 61.0, CREAM)]);
            all.extend([(128.0, 22.0), (160.0, 20.0), (112.0, 50.0), (145.0, 48.0), (178.0, 50.0), (128.0, 78.0), (161.0, 80.0)].map(|(x, y)| part(x, y, 13.0, 13.0, 7.0, print(0xD5CBB6))));
            all.extend([(36.0, 34.0, 44.0), (20.0, 60.0, 60.0), (40.0, 86.0, 42.0)].map(|(x, y, w)| part(x, y, w, 7.0, 3.0, turquoise)));
            all.push(word(226.0, 14.0, "!", 76.0, ACCENT));
        }
        Rule::Oncoming => {
            all.extend(car(24.0, 14.0, turquoise));
            all.extend(car(24.0, 80.0, ACCENT));
            all.extend(car(192.0, 48.0, PINK));
            all.extend([word(122.0, 4.0, "›", 66.0, CREAM), word(122.0, 68.0, "›", 66.0, CREAM), word(162.0, 36.0, "‹", 66.0, PINK)]);
        }
        Rule::Soda => {
            all.extend([part(88.0, 50.0, 132.0, 50.0, 14.0, PINK), part(212.0, 60.0, 34.0, 30.0, 6.0, PINK), part(244.0, 56.0, 12.0, 38.0, 4.0, ACCENT), part(126.0, 50.0, 48.0, 50.0, 0.0, CREAM)]);
            all.extend([(66.0, 58.0, 30.0), (40.0, 42.0, 34.0), (38.0, 78.0, 28.0), (12.0, 58.0, 26.0), (16.0, 28.0, 18.0), (8.0, 100.0, 16.0)].map(|(x, y, s)| part(x, y, s, s, s, CREAM)));
            all.push(word(136.0, 50.0, "19", 32.0, PINK));
        }
        Rule::Fog => {
            all.extend(car(108.0, 50.0, PINK));
            all.extend([(24.0, 24.0, 150.0), (120.0, 46.0, 160.0), (10.0, 68.0, 170.0), (96.0, 90.0, 190.0), (30.0, 112.0, 150.0)].map(|(x, y, w)| part(x, y, w, 15.0, 8.0, print(0xD9DEE8).with_alpha(0.86))));
        }
    }
    El::new(Node { width: px(300.0 * k), height: px(150.0 * k), flex_shrink: 0.0, ..default() }).kids(all)
}
