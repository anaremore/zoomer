//! Party Night on the screen: the standings after an event, the cards with silly rules, and the
//! ceremony at the end. What is played, what it is worth and who picks is up to the server.

use bevy::prelude::*;
use protocol::{Event, NOBODY, Night, Rule, Silly, Stage, total};
use sim::Road;

use super::{
    Id,
    events::{event_name, still},
    pages::{View, chat_box, heading, player_color, tag, what_next},
    ui::{El, INK, Rows, bold, column, dot, line, medium, panel, space, spring},
};
use crate::{
    hud::{ACCENT, CREAM, DIM, EMPTY, PANEL, PINK},
    hurry,
    net::{Player, Room},
    podium,
};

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
    // Only whoever has to pick is in a hurry.
    let ink = if hurry::picks(v.session) { hurry::ink(left) } else { ACCENT };
    line(12.0).kids([medium(text, 23.0, DIM), wide_cell(54.0, bold(format!("{left:.0}"), 44.0, ink))])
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
        false => "Leave the lobby",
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
    let mut all = match night.stage {
        Stage::Picking { picker, offers, .. } => picking(v, room, night, picker, offers, rows),
        Stage::Reveal { silly, .. } if night.is_downhill() => draw(v, room, night, silly, rows),
        Stage::Reveal { silly, by, .. } => reveal(v, room, night, silly, by, rows),
        // `Playing` only lasts a moment here.
        Stage::Standings { .. } | Stage::Playing | Stage::Over => standings(v, room, night, rows),
    };
    if v.session.house.chat {
        all.push(chat_box(v, rows, WIDE, 84.0));
    }
    all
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

/// What a rule is like, as wide as this. A card shows less of the sky and the road.
fn scene(rule: Rule, width: f32, height: f32) -> El {
    let whole = width * 290.0 / 560.0;
    let mut inside = El::new(Node { width: px(width), height: px(whole), position_type: PositionType::Absolute, top: px((height - whole) / 2.0), ..default() });
    inside.rule = Some(rule);
    El::new(Node { width: px(width), height: px(height), flex_shrink: 0.0, overflow: Overflow::clip(), ..default() }).kids([inside])
}

/// One rule as a card. It can be chosen if `id` is there.
fn card(rule: Rule, id: Option<Id>, rows: Rows) -> El {
    let lit = id.is_some_and(|id| rows.focused(id));
    let ink = |normal: Color| if lit { INK } else { normal };
    let wide = (WIDE - 2.0 * 20.0) / 3.0;
    let mut picture = scene(rule, wide - 10.0, 176.0);
    if rule.is_for_leader() {
        let mut only = tag("ONLY THE LEADER", PINK, CREAM);
        (only.node.position_type, only.node.left, only.node.top) = (PositionType::Absolute, px(10), px(10));
        picture = picture.kids([only]);
    }
    let mut words = column(2.0).kids([bold(rule.name(), 40.0, ink(CREAM)), medium(rule.text(), 25.0, ink(DIM)).wrap(410.0)]);
    (words.node.padding, words.node.height) = (UiRect::axes(px(18), px(10)), px(150));
    let mut el = column(0.0).kids([picture, words]).fill(if lit { ACCENT } else { PANEL.with_alpha(0.975) }).edge(if lit { ACCENT } else { EMPTY });
    (el.node.width, el.node.border, el.node.flex_shrink) = (px(wide), UiRect::all(px(5)), 0.0);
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
    let picture = scene(silly.rule, 560.0, 290.0);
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
    let picture = scene(silly.rule, 500.0, 230.0);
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
