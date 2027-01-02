//! The end of a round played alone: how it went, how good that was, what came of it, and what to
//! do next. `sheet` says what there is to tell, and `card` draws it.
//!
//! The menus show it as `Page::Finish`, so its buttons work like all others, but the game goes on
//! behind it and nothing pauses. In a match the same card shows while the slow motion runs, without
//! buttons, as the match goes on for the others: see `beside`.
//!
//! **Text never leaves the card.** Everything on it goes through `text`, which wraps, and names as
//! wide as they get are written smaller. The menu walk measures all of it with the longest texts.

use bevy::prelude::*;
use sim::{COUNTDOWN_TICKS, CarKind, Event, MOST_TICKS, Mode, Phase, Road, STROKE_SECONDS};

use crate::{
    Game,
    audio::GameEvent,
    bests,
    binds::{Action, Names},
    boards::{Boards, Fate},
    clips::Told,
    dirt::Laps,
    finale::{Finale, thousands},
    highway,
    hud::{ACCENT, CREAM, DIM, EMPTY, PANEL, PINK, against_par},
    input::Device,
    legends::{self, Prize},
    menu::{
        Id, Menu,
        ui::{El, Fonts, INK, Rows, bold, column, line, medium, spring},
    },
    net::{Session, Status},
    scene::Draw,
    settings::Settings,
    shop,
};

/// Of the whole card, and of what is on it.
pub const WIDE: f32 = 572.0;
const EDGE: f32 = 6.0;
const PAD: f32 = 26.0;
const INNER: f32 = WIDE - EDGE - 2.0 * PAD;
/// News beside their mark.
const NEWS: f32 = INNER - MARK - 12.0;
/// A small drawing takes this much room, and this much of that is for the round ones.
const MARK: f32 = 46.0;
const ROUND: f32 = 24.0;

/// Seconds after the end until each part comes in. The first ones are up at the line, and the
/// others follow once the film has cut to the driver, counted from there.
const HEADLINE: f32 = 0.08;
const RESULT: f32 = 0.18;
const HOW_GOOD: f32 = 0.45;
const GOAL: f32 = 0.05;
const STYLE: f32 = 0.15;
const NEWS_IN: f32 = 0.3;
const BUTTONS: f32 = 0.42;
/// Everything is there, and the buttons can be pressed.
const ALL_IN: f32 = 0.75;
/// How long one part takes to come in.
const COMES: f32 = 0.2;

/// How a part of the card moves, by the seconds since the end of the round.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// Rises into its place.
    Rise(f32),
    /// Jumps out, a little too big at first.
    Pop(f32),
    /// A bit of confetti: when, where to, and how fast it turns.
    Fly(f32, Vec2, f32),
    /// The style points, counting up, and the total they drop into.
    Count,
    Bank,
    /// The card of a run of Cut Up: it slides in, and its points count up.
    Slide,
    Points(u32),
}

/// How this round compares with the player's best one, if it counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// In steps, like `bests::ticks`. None if there was nothing to beat.
    pub before: Option<u32>,
    /// The best by older rules, if there is none by these.
    pub older: Option<u32>,
}

/// What a line of news is about.
#[derive(Clone, Copy, Debug, PartialEq)]
enum About {
    Car,
    Unlocked,
    Place,
    Waiting,
    Tip,
}

#[derive(Clone, Debug, PartialEq)]
struct Item {
    about: About,
    text: String,
    /// Good enough to stand out.
    loud: bool,
}

/// Style points of the round, by what earned them.
#[derive(Clone, Debug, PartialEq)]
struct Style {
    total: u32,
    parts: Vec<String>,
    /// They go to the player.
    saved: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub id: Id,
    pub text: String,
    /// More about it, on the right.
    pub more: String,
    /// It stays in its place, but can't be chosen now.
    pub off: bool,
}

impl Button {
    pub fn new(id: Id, text: &str, more: String) -> Self {
        Self { id, text: text.into(), more, off: false }
    }
}

/// All that there is to say.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    headline: String,
    /// Whose round it is, or what is being tried on.
    whose: Option<String>,
    result: String,
    unit: &'static str,
    /// In golf: what the result is made of, and how that is for this course. In laps: the best, and all of them.
    sum: Option<[String; 2]>,
    best: Option<(bool, String)>,
    goal: Option<String>,
    style: Option<Style>,
    news: Vec<Item>,
    buttons: Vec<Button>,
    /// Mini golf has its card, and needs only the buttons.
    putts: bool,
    /// The film has cut to the driver, where there is room for all of it.
    full: bool,
    /// When that is.
    cut: f32,
    confetti: bool,
}

/// Whether the end of a round played alone is on the screen, or that of a run of Cut Up.
pub fn is_up(game: &Game, session: &Session) -> bool {
    if game.wreck.is_some() {
        return highway::is_told(game);
    }
    let over = game.world.phase == Phase::Done && !game.backdrop && session.status != Status::Playing;
    // The card of mini golf comes when the film is over.
    over && game.finale.is_some_and(|f| game.world.putt.is_none() || f.is_over())
}

/// Whether all of it is there. Until then a press only brings that about.
pub fn is_ready(game: &Game) -> bool {
    if game.wreck.is_some() {
        return highway::may_choose(game);
    }
    game.finale.is_some_and(|f| f.is_over() || f.age > f.cut() + ALL_IN)
}

/// "2.4", and never "0.0".
pub fn gap(ticks: u32) -> String {
    let seconds = bests::seconds(ticks);
    if seconds < 0.095 { format!("{:.2}", seconds.max(0.01)) } else { format!("{seconds:.1}") }
}

/// A new best and by how much, or how far from it.
fn compare(mark: Mark, ticks: u32, race: bool, today: bool) -> (bool, String) {
    let better = if race { "faster" } else { "better" };
    match mark.before {
        None if today => (false, "Your first one today. Now beat it".into()),
        None if let Some(older) = mark.older => (false, format!("New rules, new best. Before: {:.1}", bests::seconds(older))),
        None => (false, "Your first one here. Now beat it".into()),
        Some(old) if ticks < old => (true, format!("{} s {better}", gap(old - ticks))),
        Some(old) if ticks == old => (false, "Exactly as good as your best".into()),
        Some(old) => (false, format!("{} s off your best, {:.1}", gap(ticks - old), bests::seconds(old))),
    }
}

/// The next thing to beat: whoever is right above us on the board, or else the target of the course.
fn goal(game: &Game, boards: Option<&Boards>) -> Option<String> {
    let (w, ticks) = (&game.world, bests::ticks(&game.world));
    if let Some(boards) = boards.filter(|b| b.above().is_some()) {
        return boards.goal(w);
    }
    // One number for all cars, so it says nothing about the one of the day.
    if game.daily.is_some() {
        return None;
    }
    let target = w.road.par_time() + w.road.par() as f32 * STROKE_SECONDS;
    let over = ticks.saturating_sub((target * sim::TICK_RATE as f32) as u32);
    (w.mode == Mode::Golf && over > 0).then(|| format!("{} s to the target of {target:.0}", gap(over)))
}

/// At most two, the most important first.
fn news(game: &Game, settings: &Settings, boards: Option<&Boards>) -> Vec<Item> {
    let mut all = Vec::new();
    let prize = legends::prize(game, settings);
    match prize {
        Prize::Won(car) => all.push(Item { about: About::Car, text: format!("{} is yours!\nFind it in your garage", car.spec().name), loud: true }),
        Prize::Dead => all.push(Item { about: About::Car, text: "It has to drive over the line to be yours".into(), loud: false }),
        _ => {}
    }
    if let Some(item) = game.earned.first() {
        let more = if game.earned.len() > 1 { format!(", and {} more", game.earned.len() - 1) } else { String::new() };
        all.push(Item { about: About::Unlocked, text: format!("Unlocked: {}{more}", item.name), loud: true });
    }
    let (mut fate, rode) = boards.map_or((Fate::None, false), |b| (b.fate, b.rode));
    // That was said before the start.
    if matches!(fate, Fate::JustForFun(_)) && game.week.is_none() {
        fate = Fate::None;
    }
    if fate != Fate::None {
        let (about, loud) = match fate {
            Fate::Said(protocol::Verdict::Counts { best, week, .. }) => (About::Place, best && week.is_some_and(|w| w.0 <= 10)),
            Fate::JustForFun(_) | Fate::Said(protocol::Verdict::Refused(_)) => (About::Tip, false),
            _ => (About::Waiting, false),
        };
        let mut item = Item { about, text: fate.text(rode), loud };
        // In the drive of the day everybody had this car.
        if let Fate::Said(protocol::Verdict::Counts { best, .. }) = fate
            && game.daily.is_some()
            && let Some((rank, of)) = boards.and_then(|b| b.among)
        {
            let still = if best { "" } else { "Still " };
            item = Item { about, text: format!("{still}#{rank} of {of} with this car this week"), loud: best && rank <= 10 };
        }
        all.push(item);
    } else if boards.is_some() && game.week.is_some() && !game.helped && !game.dropped && !game.is_watching() && game.world.played > MOST_TICKS - COUNTDOWN_TICKS {
        all.push(Item { about: About::Tip, text: "Too long for the leaderboards. They stop at 15 minutes".into(), loud: false });
    }
    if let Prize::Tip(car) = prize
        && all.iter().all(|i| !i.loud)
    {
        all.push(Item { about: About::Tip, text: tip(car), loud: false });
    }
    // The badge says it already.
    if game.daily.is_none() && boards.is_some_and(|b| b.honor().is_some()) {
        all.retain(|i| i.about != About::Place);
    }
    all.truncate(2);
    all
}

fn tip(car: CarKind) -> String {
    format!("Some nights {} drives here. Steal it, and finish in it to keep it", car.spec().name)
}

/// The course after this one, as in the menu, where the putting course is a mode of its own and a dirt track has other
/// vehicles and somebody to beat.
pub fn next_course(road: Road) -> Road {
    let next = Road::EVERY[(road.place() + 1) % Road::EVERY.len()];
    if next == Road::PuttPalace || next.is_dirt() { next_course(next) } else { next }
}

/// The one key that did this before there were buttons.
pub fn again(names: Names) -> String {
    names.one(Action::Again).filter(|_| names.device == Device::Keyboard).unwrap_or_default()
}

fn buttons(game: &Game, settings: &Settings, names: Names) -> Vec<Button> {
    let button = Button::new;
    let key = || again(names);
    if game.is_watching() {
        return vec![button(Id::QuitToMenu, "Back to the leaderboards", String::new())];
    }
    if settings.trial.is_some() {
        return vec![button(Id::QuitToMenu, "Back to the shop", String::new()), button(Id::Restart, "See it again", key())];
    }
    let mut all = vec![button(Id::Restart, "Go again", key())];
    // From the drive of the day it would write into what the player has set up.
    // And there is only one for mini golf, and one hill.
    if game.daily.is_none() && game.world.putt.is_none() && !game.world.is_downhill() {
        all.push(button(Id::NextCourse, "Next course", next_course(game.world.road).name().into()));
    }
    if game.week.is_some() && !game.helped && !settings.server.is_empty() && (Road::ALL.contains(&game.world.road) || game.world.putt.is_some() || game.world.is_downhill()) {
        all.push(button(Id::ThisBoard, "Leaderboard", String::new()));
    }
    // Its key has no room beside the leaderboard.
    all.push(button(Id::SaveClip, "Save a clip", String::new()));
    all.push(button(Id::QuitToMenu, "Main menu", String::new()));
    all
}

pub fn sheet(game: &Game, settings: &Settings, boards: Option<&Boards>, laps: &Laps, names: Names, online: bool) -> Option<Sheet> {
    let (w, finale) = (&game.world, game.finale.as_ref()?);
    let race = w.mode == Mode::Race;
    let strokes = w.net_strokes();
    let whose = game.shows().map(|who| format!("{who}'s round"));
    let whose = whose.or_else(|| Some(format!("Trying {}", shop::tried(settings.trial?)?)));
    let boards = boards.filter(|_| !online);
    let mark = game.mark.filter(|_| !online && whose.is_none());
    let mut parts: Vec<String> = finale.parts().into_iter().map(|(name, points)| format!("{name} {}", thousands(points))).collect();
    let off = w.style_strokes().min(w.strokes);
    if off > 0 {
        parts.push(format!("{off} {} off", if off == 1 { "stroke" } else { "strokes" }));
    }
    let own = mark.is_some() || game.week.is_some() && !game.is_watching();
    Some(Sheet {
        headline: if race { "FINISH!" } else { "IN THE HOLE!" }.into(),
        result: format!("{:.1}", w.score()),
        unit: if race { "s" } else { "" },
        sum: if race {
            let best = laps.best().filter(|_| w.road.is_dirt());
            best.map(|best| [format!("best lap {best:.2} s"), laps.done.iter().map(|t| format!("{t:.2}")).collect::<Vec<_>>().join("   ")])
        } else {
            let s = if strokes == 1 { "" } else { "s" };
            Some([format!("{:.1} s + {strokes} stroke{s}", w.clock), against_par(strokes, w.road.par())])
        },
        best: mark.map(|m| compare(m, bests::ticks(w), race, game.daily.is_some())),
        goal: if own && !online { goal(game, boards) } else { None },
        style: (finale.total() > 0).then(|| Style { total: finale.total(), parts, saved: finale.is_saved() }),
        news: if whose.is_none() { news(game, settings, boards) } else { vec![] },
        buttons: if online { vec![] } else { buttons(game, settings, names) },
        putts: w.putt.is_some(),
        full: finale.applause().is_some(),
        cut: finale.cut(),
        confetti: settings.effects.throws_paper(),
        whose,
    })
}

// ---------------------------------------------------------------- Drawing

/// Goes on in the next line rather than over the edge.
fn text(el: El) -> El {
    el.wrap(INNER)
}

fn act(mut el: El, act: Act) -> El {
    el.act = Some(act);
    el
}

/// Something at a place of its own.
fn part(left: f32, top: f32, width: f32, height: f32) -> Node {
    Node { position_type: PositionType::Absolute, left: px(left), top: px(top), width: px(width), height: px(height), ..default() }
}

/// A small drawing for a line of news.
fn drawing(about: About, ink: Color) -> El {
    let full = |left, top, width, height, round: f32| {
        El::new(Node { border_radius: BorderRadius::all(px(round)), ..part(left, top, width, height) }).fill(ink)
    };
    let ring = El::new(Node { border: UiRect::all(px(3)), border_radius: BorderRadius::MAX, ..part(1.0, 1.0, 22.0, 22.0) }).edge(ink);
    if about == About::Car {
        let mut car = El::new(Node { width: px(MARK), height: px(MARK / 2.0), flex_shrink: 0.0, margin: UiRect::top(px(10)), ..default() });
        car.won = Some(ink);
        return car;
    }
    let parts = match about {
        About::Car => vec![],
        // A lock that is open.
        About::Unlocked => vec![
            El::new(Node { border: UiRect::new(px(3), px(3), px(3), px(0)), border_radius: BorderRadius::top(px(7)), ..part(9.0, 1.0, 13.0, 10.0) }).edge(ink),
            full(2.0, 11.0, 15.0, 12.0, 2.0),
        ],
        // The steps for the first three.
        About::Place => vec![full(1.0, 12.0, 7.0, 10.0, 0.0), full(9.0, 4.0, 7.0, 18.0, 0.0), full(17.0, 15.0, 7.0, 7.0, 0.0)],
        // A clock.
        About::Waiting => vec![ring, full(11.0, 6.0, 2.5, 7.0, 0.0), full(11.0, 11.0, 6.0, 2.5, 0.0)],
        About::Tip => vec![ring, full(10.75, 6.0, 2.5, 2.5, 0.0), full(10.75, 10.0, 2.5, 8.0, 0.0)],
    };
    El::new(Node { width: px(ROUND), height: px(ROUND), flex_shrink: 0.0, margin: UiRect::new(px((MARK - ROUND) / 2.0), px((MARK - ROUND) / 2.0), px(2), px(0)), ..default() }).kids(parts)
}

/// Wraps its pieces, as many in a line as there is room for.
fn pieces(gap: f32) -> El {
    El::new(Node {
        width: percent(100),
        flex_wrap: FlexWrap::Wrap,
        align_items: AlignItems::Center,
        column_gap: px(gap),
        row_gap: px(5),
        ..default()
    })
}

/// A box with a word or two in it.
fn chip(inner: El, fill: Color) -> El {
    El::new(Node { padding: UiRect::axes(px(10), px(1)), flex_shrink: 0.0, ..default() }).fill(fill).kids([inner])
}

fn rule() -> El {
    El::new(Node { width: percent(100), height: px(2), flex_shrink: 0.0, ..default() }).fill(EMPTY)
}

/// Out of the sign for a new best.
fn confetti() -> Vec<El> {
    const BITS: usize = 22;
    (0..BITS)
        .map(|i| {
            let (turn, far) = (i as f32 * 2.4, 0.5 + 0.5 * (i as f32 * 0.618).fract());
            let way = Vec2::new(turn.cos() * 230.0, turn.sin() * 120.0 - 90.0) * far;
            let color = [ACCENT, PINK, CREAM, Color::srgb(0.10, 0.66, 0.60)][i % 4];
            let bit = El::new(part(80.0, 14.0, 8.0, if i % 3 == 0 { 8.0 } else { 15.0 })).fill(color);
            act(bit, Act::Fly(HOW_GOOD + 0.05, way, turn.sin() * 9.0))
        })
        .collect()
}

/// Headline, result, and how good that was.
fn top(s: &Sheet) -> Vec<El> {
    let mut all = vec![act(text(bold(&s.headline, 36.0, CREAM)), Act::Rise(HEADLINE))];
    all.extend(s.whose.as_ref().map(|who| {
        let size = if who.chars().count() > 20 { 20.0 } else { 26.0 };
        act(text(medium(who, size, DIM)), Act::Rise(HEADLINE))
    }));
    // Its line is much taller than its digits.
    let mut number = bold(&s.result, 98.0, CREAM).shadow(4.0);
    number.node.margin = UiRect::new(px(-2), px(0), px(-20), px(-20));
    let mut unit = bold(s.unit, 44.0, CREAM);
    unit.node.margin = UiRect::top(px(28));
    let mut result = line(12.0).kids([number]);
    if !s.unit.is_empty() {
        result = result.kids([unit]);
    }
    if let Some([sum, par]) = &s.sum {
        let mut beside = column(0.0).kids([medium(sum, 23.0, CREAM), medium(par, 21.0, DIM)]);
        beside.node.margin = UiRect::new(px(6), px(0), px(6), px(0));
        result = result.kids([beside]);
    }
    all.push(act(result, Act::Rise(RESULT)));
    all.extend(s.best.as_ref().map(|(new, by)| {
        if !new {
            return act(text(medium(by, 25.0, CREAM)), Act::Rise(HOW_GOOD));
        }
        let sign = chip(bold("NEW BEST", 28.0, INK), ACCENT).kids(s.confetti.then(confetti).into_iter().flatten());
        pieces(14.0).kids([act(sign, Act::Pop(HOW_GOOD)), act(bold(by, 28.0, ACCENT), Act::Rise(HOW_GOOD + 0.1))])
    }));
    all
}

fn style(s: &Style, cut: f32) -> El {
    let mut count = bold("", 34.0, ACCENT);
    count.act = Some(Act::Count);
    let mut bank = medium("", 21.0, DIM);
    bank.act = Some(Act::Bank);
    let mut whole = column(4.0).kids([line(12.0).kids([count, spring()]).kids(s.saved.then_some(bank))]);
    let parts = s.parts.iter().map(|p| chip(medium(p, 19.0, CREAM), EMPTY));
    whole = whole.kids((!s.parts.is_empty()).then(|| pieces(6.0).kids(parts)));
    act(whole, Act::Rise(cut + STYLE))
}

fn item(i: &Item) -> El {
    let ink = if i.loud { ACCENT } else { DIM };
    let words = if i.loud { bold(&i.text, 22.0, CREAM) } else { medium(&i.text, 20.0, DIM) };
    let mut row = line(12.0).kids([drawing(i.about, ink), words.wrap(NEWS)]);
    row.node.align_items = AlignItems::Start;
    row
}

/// A button as wide as this, or as there is room for.
fn button(b: &Button, rows: Rows, size: f32, width: Option<f32>) -> El {
    let ink = |normal| rows.ink(b.id, normal);
    let mut el = if b.off { rows.waiting(&b.text, size) } else { rows.button(b.id, &b.text, size) };
    match width {
        Some(width) => el.node.width = px(width),
        None => (el.node.width, el.node.flex_grow, el.node.flex_basis) = (auto(), 1.0, px(0)),
    }
    if !rows.focused(b.id) {
        el = el.fill(EMPTY.with_alpha(0.75));
    }
    el.kids((!b.more.is_empty()).then(|| spring())).kids((!b.more.is_empty()).then(|| medium(&b.more, size * 0.82, ink(DIM))))
}

/// The first `wide` of them below each other, and the rest side by side.
pub fn all_buttons(buttons: &[Button], wide: usize, rows: Rows) -> Vec<El> {
    let wide = wide.min(buttons.len());
    let mut all: Vec<El> = buttons[..wide].iter().enumerate().map(|(i, b)| button(b, rows, if i == 0 { 35.0 } else { 27.0 }, Some(INNER))).collect();
    if buttons.len() > wide {
        // Three of them only fit in smaller type.
        let (size, edge) = if buttons.len() - wide > 2 { (24.0, 10.0) } else { (27.0, 16.0) };
        let rest = buttons[wide..].iter().map(|b| {
            let mut el = button(b, rows, size, None);
            el.node.padding = UiRect::axes(px(edge), px(0));
            el
        });
        all.push(El::new(Node { width: px(INNER), column_gap: px(6), ..default() }).kids(rest));
    }
    all
}

/// The whole of it, on the right, where the film leaves room.
pub fn card(s: &Sheet, focus: Option<Id>) -> El {
    let rows = Rows(focus, 0);
    let whole = El::new(Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() });
    if s.putts {
        // Under the card with the strokes.
        let row = El::new(Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            bottom: percent(13),
            justify_content: JustifyContent::Center,
            column_gap: px(10),
            ..default()
        });
        let wide = |b: &Button| 60.0 + 17.0 * b.text.chars().count() as f32 + 14.0 * b.more.chars().count() as f32;
        return whole.kids([row.kids(s.buttons.iter().map(|b| button(b, rows, 30.0, Some(wide(b))).fill(if rows.focused(b.id) { ACCENT } else { PANEL })))]);
    }
    let mut card = El::new(Node {
        flex_direction: FlexDirection::Column,
        width: px(WIDE),
        max_height: percent(100),
        flex_shrink: 0.0,
        padding: UiRect::axes(px(PAD), px(16)),
        border: UiRect::left(px(EDGE)),
        row_gap: px(9),
        ..default()
    })
    .fill(PANEL.with_alpha(0.95))
    .edge(ACCENT)
    .kids(top(s));
    if s.full {
        card = card
            .kids(s.goal.as_ref().map(|goal| act(text(medium(goal, 25.0, ACCENT)), Act::Rise(s.cut + GOAL))))
            .kids(s.style.as_ref().map(|_| rule()))
            .kids(s.style.as_ref().map(|it| style(it, s.cut)))
            .kids((!s.news.is_empty()).then(rule))
            .kids(s.news.iter().map(|i| act(item(i), Act::Rise(s.cut + NEWS_IN))));
        if !s.buttons.is_empty() {
            let rise = |(i, el)| act(el, Act::Rise(s.cut + BUTTONS + 0.04 * i as f32));
            let mut buttons = column(6.0).kids(all_buttons(&s.buttons, 2, rows).into_iter().enumerate().map(rise));
            buttons.node.margin = UiRect::top(px(5));
            card = card.kids([buttons]);
        }
    }
    let side = El::new(Node {
        position_type: PositionType::Absolute,
        right: percent(4),
        // In the sky until the film cuts to the driver, whom it must not cover.
        top: percent(if s.full { 3.0 } else { 13.0 }),
        bottom: percent(12.5),
        flex_direction: FlexDirection::Column,
        // It grows upwards, so late news never move a button away from under somebody's finger.
        justify_content: if s.full { JustifyContent::End } else { JustifyContent::Start },
        ..default()
    });
    whole.kids([side.kids([card])])
}

// ---------------------------------------------------------------- Showing

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (beside, animate).chain().after(Draw).in_set(Told).after(crate::menu::draw));
}

/// In a match: next to our own finish in slow motion.
fn beside(
    mut commands: Commands,
    (game, session, settings, menu): (Res<Game>, Res<Session>, Res<Settings>, Res<Menu>),
    (controls, labels): (Res<crate::input::Controls>, Res<crate::binds::Labels>),
    (fonts, laps): (Res<Fonts>, Res<Laps>),
    mut shown: Local<Option<(El, Entity)>>,
) {
    let on = session.status == Status::Playing && !menu.open && game.ending().is_some() && game.world.putt.is_none();
    let names = Names::new(&controls, &settings, &labels);
    let page = on.then(|| sheet(&game, &settings, None, &laps, names, true)).flatten().map(|s| card(&s, None));
    if shown.as_ref().map(|s| &s.0) == page.as_ref() {
        return;
    }
    if let Some((_, old)) = shown.take() {
        commands.entity(old).despawn();
    }
    if let Some(page) = page {
        let root = page.spawn(&mut commands, &fonts, None, 0.0);
        *shown = Some((page, root));
    }
}

/// Where every part is by now, which only depends on how long ago the round ended.
fn animate(
    game: Res<Game>,
    mut parts: Query<(&Act, &mut UiTransform, &mut Visibility, Option<&mut Text>)>,
    mut before: Local<f32>,
    mut sounds: MessageWriter<GameEvent>,
) {
    let finale: Option<&Finale> = game.finale.as_ref();
    let age = finale.map_or(0.0, |f| f.age);
    let was = std::mem::replace(&mut *before, age);
    let news = game.mark.is_some_and(|m| m.before.is_some_and(|old| bests::ticks(&game.world) < old));
    if news && (was..age).contains(&HOW_GOOD) {
        sounds.write(GameEvent(Event::StyleStroke));
    }
    for (act, mut place, mut seen, words) in &mut parts {
        let mut new = UiTransform::default();
        let mut on = true;
        let say = match *act {
            Act::Rise(at) => {
                let left = (1.0 - (age - at) / COMES).clamp(0.0, 1.0);
                new.translation = Val2::px(0.0, 16.0 * left * left);
                on = age > at;
                None
            }
            Act::Pop(at) => {
                let t = ((age - at) / 0.3).clamp(0.0, 1.0);
                new.scale = Vec2::splat(1.0 - (1.0 - t).powi(3) * (1.0 - 3.2 * t));
                on = age > at;
                None
            }
            Act::Fly(at, way, spin) => {
                let t = age - at;
                let out = way * (1.0 - (-3.0 * t).exp());
                new.translation = Val2::px(out.x, out.y + 170.0 * t * t);
                new.rotation = Rot2::radians(spin * t);
                // Gets smaller instead of paler.
                new.scale = Vec2::splat(((1.3 - t) / 0.5).clamp(0.0, 1.0));
                on = (0.0..1.3).contains(&t);
                None
            }
            Act::Slide => {
                new.translation = Val2::px(700.0 * (1.0 - highway::come(&game).0), 0.0);
                None
            }
            Act::Points(all) => Some(thousands((all as f32 * highway::come(&game).1) as u32)),
            Act::Count => finale.map(|f| format!("+{} style", thousands(f.counted()))),
            Act::Bank => finale.map(|f| f.banked().map_or(String::new(), |n| format!("{} saved", thousands(n)))),
        };
        place.set_if_neq(new);
        seen.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        if let Some((say, mut words)) = say.zip(words)
            && words.0 != say
        {
            words.0 = say;
        }
    }
}
