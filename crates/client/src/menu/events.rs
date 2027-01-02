//! What a group plays next: a page with a card for every event, and one with all the rules.

use bevy::prelude::*;
use protocol::{Event, House, Mode::{Getaway, Golf, Race}};
use sim::{Forecast, Harm, Mode, Road};

use super::{
    Id, party,
    pages::{self, View, fact, house_rules, low},
    ui::{El, INK, Rows, bold, column, dot, line, medium, panel, space, spring},
};
use crate::{
    hud::{ACCENT, CREAM, DIM, EMPTY},
    net::{Room, to_wire},
    settings::MatchSetup,
};

const fn event(mode: protocol::Mode, road: Road) -> Event {
    Event { mode, road: road as u8 }
}

/// All that there are cards for, golf and races in the same order as in the menu. Every other combination is on the
/// page with the rules. A new kind of match goes in here, and has a card then.
const EVENTS: [Event; 27] = [
    Event::PARTY,
    event(Race, Road::CarMeet),
    event(Race, Road::Casino),
    event(Golf, Road::PuttPalace),
    event(Golf, Road::LongDrive),
    event(Golf, Road::CoastBends),
    event(Golf, Road::RoughSide),
    event(Golf, Road::MidnightSpiral),
    event(Golf, Road::BeachBoulevard),
    event(Golf, Road::QuarryDrop),
    event(Golf, Road::MovieStudio),
    event(Golf, Road::FinalApproach),
    event(Race, Road::LongDrive),
    event(Race, Road::CoastBends),
    event(Race, Road::RoughSide),
    event(Race, Road::MidnightSpiral),
    event(Race, Road::BeachBoulevard),
    event(Race, Road::QuarryDrop),
    event(Race, Road::MovieStudio),
    event(Race, Road::FinalApproach),
    event(Race, Road::DivotDowns),
    event(Race, Road::BunkerHill),
    event(Race, Road::CutUp),
    event(Race, Road::Downhill),
    event(Getaway, Road::LongDrive),
    event(Getaway, Road::RoughSide),
    event(Getaway, Road::CutUp),
];

/// Those that can be played on this server. No course is left without a card. Nobody has a party alone, but
/// in a lobby the others can be bots.
fn events(house: &House, alone: bool) -> Vec<Event> {
    let mut all: Vec<Event> = EVENTS.into_iter().filter(|e| house.offers(*e) && !(alone && *e == Event::PARTY)).collect();
    for road in Road::EVERY {
        if !all.iter().any(|e| e.road == road.index()) {
            all.extend([Golf, Race].map(|mode| event(mode, road)).into_iter().find(|e| house.offers(*e)));
        }
    }
    all
}

pub fn event_name(event: Event) -> String {
    let road = Road::from_index(event.road);
    match event.mode {
        _ if event == Event::PARTY => "Party Night".into(),
        _ if road == Road::PuttPalace => format!("Mini Golf at {}", road.name()),
        _ if road == Road::CutUp && event.mode != Getaway => pages::mode_name(road, Race).into(),
        _ if road.is_meet() => format!("Meet at {}", road.name()),
        Golf if road == Road::Downhill => "Downhill with a ball".into(),
        _ if road == Road::Downhill => pages::mode_name(road, Race).into(),
        Getaway => format!("Getaway on {}", road.name()),
        Golf => format!("Golf on {}", road.name()),
        // One races on a road, but at a track.
        Race if road.is_dirt() => format!("Race at {}", road.name()),
        Race => format!("Race on {}", road.name()),
    }
}

/// How it is played, in one line. What is as usual and nobody would ask about is left out.
pub fn rules_line(s: &MatchSetup) -> String {
    if s.is_cut_up() {
        return format!("The best run wins, contact {}", if s.contact { "on" } else { "off" });
    }
    if s.is_downhill() {
        return "Four rounds, cars are drawn, contact on".into();
    }
    if s.is_meet() {
        return format!("Come and go as you like, contact {}", if s.contact { "on" } else { "off" });
    }
    let mut all = vec![match s.density {
        _ if s.road == Road::ShortGame => "short game",
        _ if s.road.is_downs() => "long game",
        _ if s.road.is_dirt() => "dirt bikes",
        _ if s.is_putt() => if s.carts { "golf carts" } else { "any car" },
        0 => "light traffic",
        1 => "medium traffic",
        2 => "heavy traffic",
        _ => "no traffic",
    }];
    all.push(match s.weather {
        Forecast::Clear => "clear",
        Forecast::Rain => "rain",
        Forecast::Surprise => "surprise weather",
    });
    if s.is_getaway() {
        return pages::capital(&all.join(", "));
    }
    all.extend(match s.harm {
        Harm::Normal => None,
        Harm::Off => Some("no damage"),
        Harm::Brutal => Some("brutal damage"),
    });
    all.push(if s.contact { "contact on" } else { "contact off" });
    all.extend((s.mode == Mode::Golf && !s.balls).then_some("hands off other balls"));
    all.extend((s.mode == Mode::Golf && !s.aim_line).then_some("no aiming line"));
    pages::capital(&all.join(", "))
}

/// The nearest setup that the server allows. None if there is none for this mode and course.
fn fit(house: &House, wish: MatchSetup) -> Option<MatchSetup> {
    let first = |now: usize, count: usize| std::iter::once(now).chain((0..count).filter(move |i| *i != now));
    first(wish.density, protocol::SPACINGS.len()).find_map(|density| {
        first(wish.harm.index().into(), Harm::ALL.len()).find_map(|harm| {
            first(wish.weather.index().into(), Forecast::ALL.len()).find_map(|weather| {
                (0..8).find_map(|other| {
                    let setup = MatchSetup {
                        density,
                        harm: Harm::from_index(harm as u8),
                        weather: Forecast::from_index(weather as u8),
                        contact: wish.contact ^ (other & 1 != 0),
                        balls: wish.balls ^ (other & 2 != 0),
                        carts: wish.carts ^ (other & 4 != 0),
                        ..wish
                    };
                    house.allows(&to_wire(&setup)).then_some(setup)
                })
            })
        })
    })
}

/// The setup for another event. What was changed by hand stays, and everything else is what suits
/// the course. `before` is from before mini golf or Cut Up, where much of it has no meaning.
pub fn pick(house: &House, was: MatchSetup, before: Option<MatchSetup>, event: Event) -> Option<MatchSetup> {
    let party = event == Event::PARTY;
    let road = if party { Road::default() } else { Road::from_index(event.road) };
    let usual = before.unwrap_or_default();
    let was = match () {
        _ if was.is_apart() => MatchSetup { seed: was.seed, ..usual },
        _ if was.is_putt() => MatchSetup { density: usual.density, ..was },
        _ => was,
    };
    let by_hand = was.contact != (was.road.contact() && !was.is_party());
    let contact = if by_hand { was.contact } else { road.contact() && !party };
    let evening = if party { protocol::Evening::Whole } else { default() };
    fit(house, MatchSetup { mode: event.mode.into(), road, contact, evening, silly: None, chase: event.mode == Getaway, ..was }).map(MatchSetup::tidy)
}

/// Puts what is played now on top of the last ones.
pub fn remember(recent: &mut Vec<MatchSetup>, setup: MatchSetup) {
    // With other traffic it is still the same.
    let setup = MatchSetup { seed: 1, ..setup };
    recent.retain(|s| *s != setup);
    recent.insert(0, setup);
    recent.truncate(KEPT);
}

/// So many of them are kept.
pub const KEPT: usize = 3;

pub fn still(road: Road, width: f32, height: f32) -> El {
    let mut el = El::new(Node { width: px(width), height: px(height), flex_shrink: 0.0, ..default() });
    el.course = Some(road);
    el
}

/// What stands for an event.
fn picture(event: Event, width: f32, height: f32) -> El {
    if event == Event::PARTY { party::collage(width, height) } else { still(Road::from_index(event.road), width, height) }
}

/// Who would like to play it.
fn wishers(room: Option<&Room>, event: Event, wide: f32) -> Vec<El> {
    let all = room.into_iter().flat_map(|r| &r.players).filter(|p| p.suggests == Some(event));
    let all: Vec<_> = all.collect();
    let tag = |kids: Vec<El>| {
        let mut el = line(6.0).fill(INK.with_alpha(0.85)).kids(kids);
        el.node.padding = UiRect::axes(px(8), px(1));
        el.node.align_self = AlignSelf::Start;
        el
    };
    // Neither the longest names nor more than two of them fit on a narrow card.
    let narrow = wide < 250.0;
    if narrow && all.len() > 2 {
        let dots = all.iter().map(|p| dot(13.0, pages::player_color(p.color)));
        return vec![tag(dots.chain([bold(format!("{} want this", all.len()), 16.0, CREAM)]).collect())];
    }
    all.iter().map(|p| {
        let name = pages::shorten(&p.name, if narrow { 12 } else { 16 });
        tag(vec![dot(13.0, pages::player_color(p.color)), bold(name, 16.0, CREAM)])
    }).collect()
}

/// All of them side by side, with the gaps.
const WIDE: f32 = 1430.0;
const GAP: f32 = 10.0;

/// With more events than this there are four rows, and the names are written on the pictures. No more than 28 fit.
const IN_THREE: usize = 21;

/// The rows have to fit on the screen: how wide a card is, how high its picture and its letters.
fn size(cards: usize) -> (f32, f32, f32) {
    if cards > IN_THREE { ((WIDE - 6.0 * GAP) / 7.0, 100.0, 15.0) } else if cards > 18 { ((WIDE - 6.0 * GAP) / 7.0, 104.0, 15.0) } else if cards > 15 { ((WIDE - 5.0 * GAP) / 6.0, 104.0, 16.0) } else { ((WIDE - 4.0 * GAP) / 5.0, 122.0, 20.0) }
}

fn card(rows: Rows, event: Event, chosen: bool, room: Option<&Room>, on_it: bool, (wide, high, letters): (f32, f32, f32)) -> El {
    let id = Id::Event(event);
    let mut names = column(3.0).kids(wishers(room, event, wide));
    (names.node.position_type, names.node.left, names.node.top) = (PositionType::Absolute, px(6), px(6));
    let narrow = wide < 250.0;
    let mut name = event_name(event);
    if narrow {
        // Shorter, because in a small window the letters are wide for their size.
        name = name.replacen(" on ", ": ", 1).replacen(" at ", ": ", 1).replacen(": The ", ": ", 1);
    }
    let mut label = line(8.0).kids([bold(name, letters, rows.ink(id, if chosen { ACCENT } else { CREAM }))]);
    (label.node.height, label.node.padding) = (px(38), UiRect::axes(px(if narrow { 5 } else { 10 }), px(0)));
    let mut above = picture(event, wide - 8.0, high).kids([names]);
    if on_it {
        label.node.height = px(26);
        (label.node.position_type, label.node.left, label.node.right, label.node.bottom) = (PositionType::Absolute, px(0), px(0), px(0));
        above = above.kids([label.fill(if rows.focused(id) { ACCENT } else { INK.with_alpha(0.85) })]);
    } else {
        above = column(0.0).kids([above, label]);
    }
    let mut el = column(0.0)
        .kids([above])
        .fill(if rows.focused(id) { ACCENT } else { EMPTY.with_alpha(0.55) })
        .edge(if rows.focused(id) || chosen { ACCENT } else { Color::NONE })
        .spot(super::ui::Spot::Item(id));
    (el.node.width, el.node.border, el.node.flex_shrink) = (px(wide), UiRect::all(px(4)), 0.0);
    el
}

/// What the player may do on the page: the host picks, and everybody else suggests.
fn is_guest(room: Option<&Room>) -> bool {
    room.is_some_and(|r| r.you != r.host)
}

/// Every event as a picture to choose, with the last ones on top.
pub fn page(v: &View, rows: Rows) -> Vec<El> {
    let room = v.room();
    let house = room.map_or(House::default(), |_| v.session.house.clone());
    let guest = is_guest(room);
    let now = room.map_or(v.settings.solo, |r| r.setup);
    let mine = room.and_then(|r| r.players.iter().find(|p| p.id == r.you)).and_then(|p| p.suggests);
    let marked = if guest { mine } else { Some(to_wire(&now).event()) };

    let wide = (WIDE - 2.0 * GAP) / 3.0;
    let recent = v.settings.recent.iter().enumerate().filter(|(_, s)| house.allows(&to_wire(s))).map(|(i, s)| {
        let id = Id::Recent(i as u8);
        let mut words = column(0.0).kids([
            bold(event_name(to_wire(s).event()), 20.0, rows.ink(id, CREAM)),
            medium(rules_line(s), 16.0, rows.ink(id, DIM)).wrap(wide - 176.0),
        ]);
        words.node.justify_content = JustifyContent::Center;
        let mut el = line(10.0)
            .kids([picture(to_wire(s).event(), 150.0, 68.0), words])
            .fill(if rows.focused(id) { ACCENT } else { EMPTY.with_alpha(0.55) })
            .edge(if rows.focused(id) { ACCENT } else { Color::NONE })
            .spot(super::ui::Spot::Item(id));
        (el.node.width, el.node.border, el.node.flex_shrink) = (px(wide), UiRect::all(px(4)), 0.0);
        el
    });
    let recent: Vec<El> = recent.collect();
    let mut all = panel(WIDE + 40.0);
    if !recent.is_empty() {
        all = all.kids([medium("Played last", 18.0, DIM), line(GAP).kids(recent), space(6.0)]);
    }
    let events = events(&house, room.is_none());
    let (size, on_it) = (size(events.len()), events.len() > IN_THREE);
    // One card is for the hill, with and without a ball.
    let is_it = |e: Event| marked == Some(e) || e.road == Road::Downhill.index() && marked.is_some_and(|m| m.road == e.road);
    let cards: Vec<El> = events.into_iter().map(|e| card(rows, e, is_it(e), room, on_it, size)).collect();
    let mut grid = El::new(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(GAP), row_gap: px(GAP), ..default() }).kids(cards);
    grid.node.width = px(WIDE);
    let note = if guest {
        "The host decides, and sees what you suggest. Choose it again to take it back."
    } else if room.is_some() {
        "Everybody sees it at once. Your own rules stay as they are."
    } else {
        "Your own rules stay as they are."
    };
    let mut last = line(16.0).kids([rows.button(Id::Back, "Back", 30.0), medium(note, 20.0, DIM)]);
    last.node.width = percent(100);
    if let Some(back) = last.kids.first_mut() {
        back.node.width = px(180);
    }
    all = all.kids([grid, space(4.0), last]);
    vec![pages::heading(if guest { "SUGGEST ONE" } else { "PICK AN EVENT" }), all]
}

/// What it is called in the rules.
fn mode_of(s: &MatchSetup) -> &'static str {
    if s.is_party() { "Party Night" } else { pages::mode_name(s.road, s.kind()) }
}

/// Everything about the next match, to change or only to read.
pub fn rules(v: &View, rows: Rows) -> Vec<El> {
    let Some(room) = v.room() else { return vec![] };
    let (s, house, host) = (&room.setup, &v.session.house, room.you == room.host);
    // For guests there are no arrows at all.
    let fact = if host { pages::among } else { fact };
    // Where the server leaves no choice, there is nothing to step through.
    let choice = |id: Id, label: &str, value: &str, bits: u32, count: usize| {
        let some = (0..count).filter(|i| bits >> i & 1 == 1).count() > 1;
        if host && some { rows.choice(id, label, value) } else { fact(label, value.into()) }
    };
    let cut_up = s.is_cut_up();
    // On the putting course there is only golf, and no traffic.
    let (hill, meet) = (s.is_downhill(), s.is_meet());
    let mut rules = vec![if meet {
        fact("Ends", "When the host closes it".into())
    } else if cut_up {
        fact("Time", pages::cut_up_time())
    } else if hill {
        fact("Rounds", pages::hill_rounds())
    } else if s.road.is_dirt() {
        match s.road.route() {
            Some(way) => choice(Id::Route, "Route", way, 0b11, 2),
            None => fact("Laps", pages::laps(s.road)),
        }
    } else if s.is_putt() {
        choice(Id::Carts, "Cars", pages::carts_name(s), house.cars.into(), 2)
    } else {
        choice(Id::Density, "Traffic", pages::density_name(s), house.traffic.into(), protocol::SPACINGS.len())
    }];
    rules.extend((host && !s.is_putt() && !cut_up && !hill && !meet && !s.road.is_dirt()).then(|| pages::each_round(rows, s, pages::pattern(v))));
    let chase = s.is_getaway();
    if chase || meet {
        rules.push(choice(Id::Weather, "Weather", s.weather.name(), house.weather.into(), Forecast::ALL.len()));
    } else if hill {
        rules.extend([choice(Id::Rolls, "Golf ball", pages::rolls_name(s), 0b11, 2), fact("Cars and twists", "Drawn for every round".into())]);
    } else if cut_up {
        rules.push(choice(Id::Begins, "Begins in", crate::highway::scenery_name(s.begins), (1 << protocol::SCENERIES) - 1, protocol::SCENERIES.into()));
    } else {
        rules.extend([
            choice(Id::Harm, "Damage", s.harm.name(), house.damage.into(), Harm::ALL.len()),
            choice(Id::Weather, "Weather", s.weather.name(), house.weather.into(), Forecast::ALL.len()),
        ]);
    }
    rules.extend((chase && s.is_on_highway()).then(|| choice(Id::Begins, "Scenery", crate::highway::scenery_name(s.begins), (1 << protocol::SCENERIES) - 1, protocol::SCENERIES.into())));
    // Without contact nobody gets arrested.
    rules.extend((!chase && !hill).then(|| choice(Id::Contact, "Contact", pages::on_off(s.contact), house.contact.into(), 2)));
    rules.extend((s.mode == Mode::Golf && !hill).then(|| choice(Id::Balls, "Hit other balls", pages::on_off(s.balls), house.balls.into(), 2)));
    rules.extend((s.mode == Mode::Golf).then(|| choice(Id::RoundLine, "Aiming line", pages::on_off(s.aim_line), 0b11, 2)));
    let hear = if house.voice { pages::hear_name(room.hear) } else { "Off here" };
    let bots = pages::wanted_bots(room);
    let all = panel(780.0)
        .kids([
            pages::course_picture(s, 180.0, v.menu.laying_out),
            low(if s.is_party() { fact("Events", format!("{} out of everything there is", protocol::EVENTS)) } else if cut_up || hill || s.is_putt() { fact("Course", pages::road_name(s.road, s.kind()).into()) } else if meet { if host { rows.choice(Id::Road, "Place", s.road.name()) } else { fact("Place", s.road.name().into()) } } else { choice(Id::Road, "Course", s.road.name(), house.courses, u32::BITS as usize) }),
        ])
        .kids([low(choice(Id::Mode, "Mode", mode_of(s), house.modes.into(), 7))])
        .kids([medium(pages::mode_rule(s), 20.0, DIM).inset(), house_rules(rules)])
        .kids([low(if host && house.voice { rows.choice(Id::Hear, "Voices in the match", hear) } else { fact("Voices in the match", hear.into()) })])
        .kids(house.voice.then(|| medium(pages::hear_note(room.hear, chase), 20.0, DIM).inset()))
        .kids((house.bots && !meet).then(|| low(if host { rows.choice(Id::Bots, "Bots", &bots) } else { fact("Bots", bots) })))
        .kids([space(6.0)])
        .kids((!host).then(|| medium(if room.hosted() { "The host can change these" } else { "They are the same every time in this lobby" }, 20.0, DIM).inset()))
        .kids([rows.button(Id::Back, "Back", 30.0)]);
    vec![pages::heading("THE NEXT MATCH"), all]
}

/// The next match in the lobby: what is played, and by which rules. Both lead to more.
pub fn next_up(room: &Room, waits: bool, rows: Rows) -> Vec<El> {
    let s = &room.setup;
    let what = match &room.night {
        // It is on already, without us.
        Some(night) => format!("{}, {}", if night.is_downhill() { "Downhill" } else { "Party Night" }, party::number(night)),
        None => event_name(to_wire(s).event()),
    };
    let more = |id: Id, el: El, word: &str, height: f32| {
        rows.row(id, height).kids([el, spring(), medium(word, 20.0, rows.ink(id, DIM)), bold("›", 32.0, rows.ink(id, ACCENT))])
    };
    let mut rules = rules_line(s);
    if room.bots.count > 0 {
        rules = format!("{rules}, bots: {}", pages::wanted_bots(room));
    }
    let event = if room.hosted() && room.night.is_none() {
        let word = if room.you == room.host { "Change" } else { "Suggest" };
        more(Id::Events, bold(&what, 30.0, rows.ink(Id::Events, CREAM)), word, 56.0)
    } else {
        let mut el = line(0.0).kids([bold(&what, 30.0, CREAM)]);
        (el.node.height, el.node.padding) = (px(56), UiRect::axes(px(16), px(0)));
        el
    };
    vec![
        pages::course_picture(s, 128.0, waits),
        event,
        more(Id::OpenRules, medium(rules, 20.0, rows.ink(Id::OpenRules, CREAM)).wrap(480.0), "Rules", 56.0),
    ]
    .into_iter()
    .collect()
}
