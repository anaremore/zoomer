//! Mini golf on the screen: the scorecard, who of the others is done, and what there is to do for
//! whoever waits for them.
//!
//! `table` draws the card. It shows between two holes, at the end, in the results of a match, and
//! for as long as `Action::Card` is held.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use bevy::prelude::*;
use sim::{
    Phase, TICK_RATE,
    putt::{self, HOLES, MOST_STROKES},
};

use crate::{
    Game,
    binds::{Action, Names},
    clips::Told,
    emotes::{Emotes, Picker},
    hud::{ACCENT, CREAM, DIM, EMPTY, PANEL},
    hurry,
    input::Controls,
    menu::{
        Menu,
        pages::tag,
        ui::{El, Fonts, INK, bold, column, dot, line, medium, space, spring},
    },
    net::{Request, Room, Session, Status},
    scene::Draw,
    settings::{PLAYER_COLORS, Settings},
    track::at,
};

/// Seconds after the last ball dropped until the card covers it, the sparkle and the audience.
const SEE_IT_DROP: f32 = 2.5;
/// Seconds the whole card stays between two holes before it makes room for others who dance.
const READ_IT: f32 = 3.0;
/// How somebody is getting on. The holes to come are 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub name: String,
    pub color: Option<u8>,
    pub you: bool,
    pub strokes: [u32; HOLES],
    /// The last thing in the row, such as the time.
    pub note: String,
    /// Gone, so they come out dim.
    pub gone: bool,
}

impl Line {
    fn total(&self) -> u32 {
        self.strokes.iter().sum()
    }
}

/// What golfers call it, in a few words.
pub fn called(strokes: u32, par: u32) -> &'static str {
    match (strokes, strokes as i32 - par as i32) {
        (1, _) => "HOLE IN ONE!",
        (MOST_STROKES.., _) => "TEN. IT HAPPENS",
        (_, ..=-3) => "ALBATROSS!",
        (_, -2) => "EAGLE!",
        (_, -1) => "BIRDIE!",
        (_, 0) => "PAR",
        (_, 1) => "BOGEY",
        (_, 2) => "DOUBLE BOGEY",
        _ => "IN AT LAST",
    }
}

pub fn against_par(strokes: u32, par: u32) -> String {
    match strokes as i32 - par as i32 {
        0 => "even par".into(),
        n if n < 0 => format!("{} under par", -n),
        n => format!("{n} over par"),
    }
}

/// Par of these holes.
fn par_of(holes: std::ops::Range<usize>) -> u32 {
    putt::holes()[holes.start..holes.end.min(HOLES)].iter().map(|h| h.par).sum()
}

/// One of these for each time the card comes up.
fn joke(hole: usize, seed: u64) -> &'static str {
    const LINES: [&str; 12] = [
        "The windmill has seen worse. Not often.",
        "Please return your cart with all of its wheels.",
        "Short pencils are at the counter. Nobody knows why they are short.",
        "Course record: 9. By a duck. It was on fire that day.",
        "Blame the wind. There is none, but blame it.",
        "If it bounced off three walls, you meant that.",
        "The ball remembers everything.",
        "Honking does not make the cup any wider.",
        "Every putt is straight if you drive around the bend.",
        "Somebody write that one down. Oh, we did.",
        "The felt was mown this morning, by a very small cow.",
        "No refunds for balls lost to gravity.",
    ];
    LINES[(hole as u64 + seed) as usize % LINES.len()]
}

const NAME: f32 = 268.0;
const CELL: f32 = 66.0;
const TOTAL: f32 = 92.0;
const NOTE: f32 = 104.0;
/// How wide a row is with everything in it.
pub const WIDE: f32 = wide(HOLES);
/// All of them, as nearly always.
pub const ALL: (usize, usize) = (0, HOLES);

const fn wide(holes: usize) -> f32 {
    NAME + CELL * holes as f32 + TOTAL + NOTE + 32.0
}

fn cell(width: f32, el: El) -> El {
    El::new(Node { width: px(width), flex_shrink: 0.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).kids([el])
}

fn row(height: f32) -> El {
    El::new(Node { width: percent(100), height: px(height), flex_shrink: 0.0, align_items: AlignItems::Center, padding: UiRect::axes(px(16), px(0)), ..default() })
}

/// The strokes on one hole, marked as on paper: a ring under par, a box over it, and two of them
/// for two. A hole in one is a gold coin.
fn mark(strokes: u32, par: u32, ink: Color) -> El {
    if strokes == 0 {
        return dot(6.0, EMPTY);
    }
    let round = |size: f32, r: BorderRadius, edge: Color, inner: El| {
        El::new(Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            border: UiRect::all(px(2.5)),
            border_radius: r,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        })
        .edge(edge)
        .kids([inner])
    };
    let number = |color: Color| bold(strokes.to_string(), 27.0, color);
    let (circle, corner) = (BorderRadius::MAX, BorderRadius::all(px(5)));
    // On a row that is chosen everything is dark.
    let (gold, dim) = if ink == INK { (INK, INK) } else { (ACCENT, DIM) };
    match strokes as i32 - par as i32 {
        _ if strokes == 1 => round(42.0, circle, gold, number(INK)).fill(ACCENT),
        ..=-2 => round(46.0, circle, gold, round(37.0, circle, gold, number(ink))),
        -1 => round(42.0, circle, gold, number(ink)),
        0 => number(ink),
        1 => round(38.0, corner, dim, number(ink)),
        _ => round(44.0, corner, dim, round(35.0, corner, dim, number(ink))),
    }
}

/// What stands over the players: these holes and their par. The one that is on is lit.
pub fn head((first, end): (usize, usize), now: Option<usize>, last: &str) -> Vec<El> {
    let lit = |i: usize| if now == Some(i) { ACCENT } else { DIM };
    let name = |text: &str, el: El| {
        El::new(Node { width: px(NAME), flex_shrink: 0.0, ..default() }).kids([medium(text, 21.0, DIM), el])
    };
    let nothing = || El::new(default());
    let holes = row(34.0)
        .kids([name("Hole", nothing())])
        .kids((first..end).map(|i| cell(CELL, bold((i + 1).to_string(), 24.0, lit(i)))))
        .kids([cell(TOTAL, medium("Total", 21.0, DIM)), cell(NOTE, medium(last, 21.0, DIM))]);
    let pars = row(32.0)
        .kids([name("Par", nothing())])
        .kids(putt::holes().iter().enumerate().take(end).skip(first).map(|(i, h)| cell(CELL, medium(h.par.to_string(), 22.0, lit(i)))))
        .kids([cell(TOTAL, medium(par_of(first..end).to_string(), 22.0, DIM)), cell(NOTE, nothing())]);
    vec![holes, pars]
}

/// One player. `ink` is for the name and the numbers.
pub fn player((first, end): (usize, usize), l: &Line, ink: Color) -> El {
    let ink = if l.gone { DIM } else { ink };
    let color = l.color.map(|c| print(PLAYER_COLORS[usize::from(c) % PLAYER_COLORS.len()].1));
    let size = match l.name.chars().count() {
        ..=9 => 28.0,
        10..=12 => 23.0,
        _ => 16.0,
    };
    let who = El::new(Node { width: px(NAME), flex_shrink: 0.0, align_items: AlignItems::Center, column_gap: px(11), overflow: Overflow::clip(), ..default() })
        .kids(color.map(|c| dot(20.0, c)))
        .kids([bold(&l.name, size, ink)])
        .kids((l.you && l.name.chars().count() < 10).then(|| tag("YOU", CREAM, INK)));
    let pars = putt::holes().iter().map(|h| h.par);
    row(54.0)
        .kids([who])
        .kids(l.strokes.iter().zip(pars).take(end).skip(first).map(|(n, par)| cell(CELL, mark(*n, par, ink))))
        .kids([cell(TOTAL, bold(l.total().to_string(), 33.0, if l.you { ACCENT } else { ink })), cell(NOTE, medium(&l.note, 21.0, if ink == INK { INK } else { DIM }))])
}

fn print(c: u32) -> Color {
    Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// What the marks mean, for whoever only knows golf from this game.
pub fn legend() -> El {
    let part = |strokes: u32, text: &str| line(8.0).kids([mark(strokes, 3, CREAM), medium(text, 18.0, DIM)]);
    line(24.0).kids([part(1, "in one"), part(2, "under par"), part(4, "over par")])
}

/// A sheet of paper for the table.
fn sheet(holes: usize) -> El {
    El::new(Node {
        flex_direction: FlexDirection::Column,
        // The words under it need this much.
        width: px(wide(holes).max(800.0) + 28.0),
        padding: UiRect::axes(px(14), px(14)),
        border: UiRect::left(px(6)),
        row_gap: px(3),
        ..default()
    })
    .fill(PANEL.with_alpha(0.96))
    .edge(ACCENT)
}

/// Everybody's card. Our own is the one in our world, which knows it first.
fn lines(game: &Game, session: &Session, settings: &Settings) -> Vec<Line> {
    let Some(round) = &game.world.putt else { return vec![] };
    let Some(room) = in_match(session) else {
        let name = match game.shows() {
            Some(who) => who.into(),
            None if settings.player_name.trim().is_empty() => "You".into(),
            None => settings.player_name.clone(),
        };
        return vec![Line { name, color: None, you: true, strokes: round.card, note: String::new(), gone: false }];
    };
    let mut all: Vec<Line> = room
        .players
        .iter()
        .filter(|p| p.playing)
        .map(|p| {
            let you = p.id == room.you;
            let strokes = if you { round.card } else { p.card.strokes.map(u32::from) };
            let done = usize::from(p.card.holes) > round.hole || you && round.done;
            let note = if !p.connected { "gone" } else if done { "" } else { "playing" };
            Line { name: p.name.clone(), color: Some(p.color), you, strokes, note: note.into(), gone: !p.connected }
        })
        .collect();
    all.sort_by_key(Line::total);
    all
}

fn in_match(session: &Session) -> Option<&Room> {
    session.room.as_ref().filter(|_| session.status == Status::Playing)
}

/// Seconds until the next hole begins, and which one that is.
fn next(game: &Game) -> Option<(usize, f32)> {
    let round = game.world.putt.as_ref()?;
    let (hole, tick) = round.next?;
    Some((hole, tick.saturating_sub(game.world.tick) as f32 / TICK_RATE as f32))
}

/// Whether the card is up, so that nothing else gets in its way.
#[derive(Resource, Default)]
pub struct Up(pub bool);

/// How long the next hole has been announced.
#[derive(Default)]
struct Since(Option<(usize, f32)>);

/// Seconds after the last ball dropped until the card comes up. Alone it is under the slot machine, but with more
/// players on it there is no room for both.
fn covers(hole: usize, alone: bool) -> f32 {
    SEE_IT_DROP + if alone { 0.0 } else { putt::encore(hole) as f32 / TICK_RATE as f32 }
}

fn is_up(game: &Game, alone: bool, held: bool, waited: f32) -> bool {
    let Some(round) = &game.world.putt else { return false };
    let quiet = !game.film.is_rolling() && game.intro().is_none();
    let over = game.world.phase == Phase::Done && !game.world.is_guided() && game.finale.is_some_and(|f| f.is_over());
    quiet && (held || over || round.done && round.next.is_some() && waited > covers(round.hole, alone))
}

/// How large the name of the hole and the joke are.
const TITLE: f32 = 34.0;
const JOKE: f32 = 20.0;

/// The card with what is said over and under it, or only the first line of it.
fn card(game: &Game, session: &Session, settings: &Settings, brief: bool) -> El {
    let Some(round) = &game.world.putt else { return El::new(default()) };
    let all = lines(game, session, settings);
    let over = game.world.phase == Phase::Done;
    let holes = round.hole + usize::from(round.done);
    let (title, more) = match next(game).filter(|_| round.done) {
        Some((hole, left)) => {
            let map = &putt::holes()[hole];
            (format!("Next: hole {}, {}", hole + 1, map.name), format!("Par {}    in {:.0}", map.par, left.ceil()))
        }
        None if over => ("ALL NINE HOLES".into(), String::new()),
        None => (format!("Hole {}, {}", round.hole + 1, round.map().name), format!("Par {}", round.map().par)),
    };
    if brief {
        let mut strip = sheet(HOLES).kids([line(20.0).kids([bold(title, 26.0, CREAM), spring(), medium(more, 23.0, ACCENT)])]);
        (strip.node.width, strip.node.padding) = (px(620), UiRect::axes(px(16), px(6)));
        return strip;
    }
    let some = game.holes();
    let me = all.iter().find(|l| l.you).map_or(0, |l| l.strokes[..holes].iter().sum());
    let so_far = if holes <= some.0 || !all.iter().any(|l| l.you) { String::new() } else { format!("You are {}", against_par(me, par_of(some.0..holes)).replace("even par", "at par")) };
    let mut under = line(20.0).kids([medium(so_far, 21.0, ACCENT), spring(), legend()]);
    under.node.padding = UiRect::axes(px(16), px(4));
    let mut top = line(20.0).kids([bold(title, TITLE, CREAM), spring(), medium(more, 26.0, ACCENT)]);
    top.node.padding = UiRect::axes(px(16), px(0));
    sheet(some.1 - some.0)
        .kids([top, space(2.0)])
        .kids(head(some, Some(round.hole).filter(|_| !over), ""))
        .kids(all.iter().map(|l| player(some, l, CREAM).fill(EMPTY.with_alpha(if l.you { 0.9 } else { 0.4 }))))
        .kids([under])
        .kids(round.done.then(|| medium(joke(round.hole, game.seed), JOKE, DIM).inset()))
}

/// In a match: the others, and whether they are done with this hole.
fn others(game: &Game, session: &Session) -> Option<El> {
    let (round, room) = (game.world.putt.as_ref()?, in_match(session)?);
    let rows = room.players.iter().filter(|p| p.playing && p.id != room.you).map(|p| {
        let done = usize::from(p.card.holes) > round.hole;
        let (text, ink) = match p.card.strokes[round.hole] {
            _ if !p.connected => ("gone".into(), DIM),
            _ if done && p.card.eager => ("ready".into(), ACCENT),
            n if done && u32::from(n) >= MOST_STROKES => ("took ten".into(), DIM),
            n if done => (format!("in, {n}"), ACCENT),
            _ => ("playing".into(), CREAM),
        };
        let name = El::new(Node { max_width: px(150), overflow: Overflow::clip(), ..default() })
            .kids([medium(&p.name, if p.name.chars().count() > 11 { 15.0 } else { 21.0 }, CREAM)]);
        line(10.0).kids([dot(14.0, print(PLAYER_COLORS[usize::from(p.color) % PLAYER_COLORS.len()].1)), name, spring(), medium(text, 20.0, ink)])
    });
    Some(corner().kids(rows))
}

/// Seconds left on this hole.
pub fn time_left(game: &Game) -> Option<f32> {
    let round = game.world.putt.as_ref()?;
    Some(round.left(game.world.tick))
}

/// The time, once there is little of it.
fn last_seconds(game: &Game) -> Option<El> {
    let round = game.world.putt.as_ref()?;
    let left = time_left(game).filter(|left| *left <= hurry::SOON && !round.done && game.world.phase == Phase::Playing)?;
    Some(corner().kids([line(10.0).kids([medium("Time on this hole", 21.0, CREAM), spring(), bold(hurry::clock(left), 38.0, hurry::ink(left))])]))
}

/// A panel in the top right, as wide as the others there.
fn corner() -> El {
    let mut el = column(2.0).fill(PANEL).edge(ACCENT);
    el.node.width = px(330);
    el.node.padding = UiRect::axes(px(16), px(8));
    el.node.border = UiRect::left(px(6));
    el
}

/// For whoever is done, and on foot until the others are.
pub fn waiting(game: &Game, session: &Session, names: Names) -> Option<[String; 2]> {
    let round = game.world.putt.as_ref()?;
    let room = in_match(session).filter(|_| round.done && round.next.is_none())?;
    let left: Vec<&str> = room
        .players
        .iter()
        .filter(|p| p.playing && p.connected && p.id != room.you && usize::from(p.card.holes) <= round.hole)
        .map(|p| &*p.name)
        .collect();
    let strokes = round.card[round.hole];
    let say = if !round.sunk { "THAT MAKES TEN".into() } else if strokes == 1 { "IN THE HOLE IN ONE".into() } else { format!("IN THE HOLE IN {strokes}") };
    let mut text = if round.watching && game.world.phase != Phase::Done { format!("Stretch your legs. Stand still to dance, or hold {} for more", names.hint(Action::Emote)) } else { String::new() };
    if !left.is_empty() {
        let who = match &left[..] {
            [one] => format!("{one} is still playing"),
            [all @ .., last] => format!("{} and {last} are still playing", all.join(", ")),
            [] => String::new(),
        };
        // The server may have less patience.
        let until = room.green.map_or(u32::MAX, |g| g.until.saturating_sub(game.world.tick)) as f32 / TICK_RATE as f32;
        let most = time_left(game).map_or(String::new(), |t| format!(", {} at most", hurry::clock(t.min(until))));
        let (view, on) = (names.hint(Action::Camera), names.hint(Action::Door));
        let watch = if game.spectates.is_some() { format!("{view} The next one, or back to you") } else { format!("{view} Watch them") };
        let on = if is_eager(room) { "You are ready to go on".into() } else { format!("{on} Ready to go on") };
        text = format!("{text}\n{who}{most}\n{watch}    {on}").trim_start().into();
    }
    Some([say, text])
}

/// We have said that we want to go on.
fn is_eager(room: &Room) -> bool {
    room.players.iter().any(|p| p.id == room.you && p.card.eager)
}

/// On the roads: who we wait for once we are done, and what to press if only bots are left.
pub fn rest(game: &Game, session: &Session, names: Names) -> Option<String> {
    let room = in_match(session).filter(|_| is_through(game))?;
    Some(if !waits_for_bots(room) {
        "Waiting for the others".into()
    } else if is_eager(room) {
        "On to the results".into()
    } else {
        format!("Only bots are still on the road    {} Don't wait for them", names.hint(Action::Door))
    })
}

fn is_through(game: &Game) -> bool {
    // Those end at a time of their own.
    let ends_for_all = game.world.putt.is_some() || game.world.chase.is_some() || game.world.is_cut_up();
    !ends_for_all && (game.world.phase == Phase::Done || game.world.is_out())
}

/// All people are through, but not everybody.
fn waits_for_bots(room: &Room) -> bool {
    let mut left = room.players.iter().filter(|p| p.playing && p.connected && p.id != room.you && p.result.is_none()).peekable();
    left.peek().is_some() && left.all(|p| p.bot)
}

/// There is no car to get into meanwhile, so the button for that says that we are ready.
fn go_on(session: Res<Session>, controls: Res<Controls>, game: Res<Game>, mut requests: MessageWriter<Request>) {
    let hole = game.world.putt.as_ref().filter(|r| r.done && r.next.is_none()).map(|r| r.hole as u8);
    let Some(hole) = hole.or_else(|| in_match(&session).filter(|room| is_through(&game) && waits_for_bots(room)).map(|_| 0)) else { return };
    if controls.newly(Action::Door) && !game.hands_off && in_match(&session).is_some_and(|room| !is_eager(room)) {
        requests.write(Request::GoOn(hole));
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Up>()
        .add_systems(Update, go_on.after(crate::advance).before(crate::clips::begin))
        .add_systems(Update, spectate.after(crate::advance).before(Draw).before(crate::clips::begin))
        .add_systems(Update, (draw, rehearse, watched).after(Draw).in_set(Told));
}

/// Letters are drawn when they are first needed, and all those of a card at once take longer than a
/// picture may. So they are asked for at the start of a hole, out of sight and one size at a time.
fn rehearse(
    mut commands: Commands,
    (game, session, settings, fonts): (Res<Game>, Res<Session>, Res<Settings>, Res<Fonts>),
    mut hole: Local<Option<usize>>,
    mut known: Local<HashSet<(u32, bool, char)>>,
    mut left: Local<BTreeMap<(u32, bool), BTreeSet<char>>>,
    mut last: Local<Option<Entity>>,
) {
    if let Some(old) = last.take() {
        commands.entity(old).despawn();
    }
    let now = game.world.putt.as_ref().map(|round| round.hole);
    if let Some(hole) = now.filter(|_| *hole != now) {
        let names: String = putt::holes().iter().map(|map| map.name).collect();
        El::new(default())
            .kids([card(&game, &session, &settings, false), bold(names + "Next:", TITLE, CREAM), medium(joke(hole, game.seed), JOKE, DIM)])
            .letters(&mut left);
        left.values_mut().for_each(|letters| letters.extend('0'..='9'));
    }
    *hole = now;
    while let Some(((size, heavy), letters)) = left.pop_first() {
        let new: String = letters.into_iter().filter(|c| known.insert((size, heavy, *c))).collect();
        if !new.is_empty() {
            let mut el = if heavy { bold(new, f32::from_bits(size), CREAM) } else { medium(new, f32::from_bits(size), CREAM) };
            el.node.position_type = PositionType::Absolute;
            let entity = el.spawn(&mut commands, &fonts, None, 0.0);
            commands.entity(entity).insert(Visibility::Hidden);
            *last = Some(entity);
            return;
        }
    }
}

fn draw(
    mut commands: Commands,
    (game, session, settings, controls, menu): (Res<Game>, Res<Session>, Res<Settings>, Res<Controls>, Res<Menu>),
    (fonts, time): (Res<Fonts>, Res<Time<Real>>),
    (emotes, picker): (Res<Emotes>, Res<Picker>),
    mut up: ResMut<Up>,
    mut since: Local<Since>,
    mut shown: Local<Option<(El, Entity)>>,
) {
    let coming = game.world.putt.as_ref().and_then(|r| r.next).map(|n| n.0);
    let passed = if game.paused { 0.0 } else { time.delta_secs() };
    since.0 = coming.map(|hole| (hole, since.0.filter(|s| s.0 == hole).map_or(0.0, |s| s.1 + passed)));
    let visible = game.world.putt.is_some() && !menu.open;
    let held = controls.holds(Action::Card) && !game.hands_off;
    let waited = since.0.map_or(0.0, |s| s.1);
    let alone = in_match(&session).is_none();
    let now = visible && is_up(&game, alone, held, waited);
    // Whoever dances beside the cup until it goes on is not to do so behind the card.
    let read = game.world.putt.is_some_and(|round| waited > covers(round.hole, alone) + READ_IT);
    let dances = emotes.me.is_some() || picker.is_open() || read && emotes.is_party();
    let brief = dances && !held && coming.is_some() && game.world.phase != Phase::Done;
    if up.0 != now {
        up.0 = now;
    }
    let page = visible.then(|| {
        let full = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
        let mut all = El::new(full);
        if now {
            // Under the reels, while the slot machine shows what a good putt has brought.
            let wins = !held && session.remotes.is_empty() && crate::palace::wins(&game.world).is_some();
            let mut middle = column(0.0);
            (middle.node.position_type, middle.node.width) = (PositionType::Absolute, percent(100));
            let below = if game.world.phase == Phase::Done { 40.0 } else if wins { 62.0 } else { 26.0 };
            (middle.node.top, middle.node.align_items) = (if brief { px(62) } else { percent(below) }, AlignItems::Center);
            all = all.kids([middle.kids([card(&game, &session, &settings, brief)])]);
        }
        let quiet = game.intro().is_none() && !game.film.is_rolling() && game.ending().is_none();
        if quiet && game.world.phase != Phase::Done || in_match(&session).is_some() && quiet {
            let mut side = column(10.0);
            (side.node.position_type, side.node.right, side.node.top) = (PositionType::Absolute, px(28), px(24));
            all = all.kids([side.kids(others(&game, &session)).kids(last_seconds(&game))]);
        }
        all
    });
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

/// Seconds that whoever watches a match stays with somebody who is done.
const LINGER: f32 = 4.0;

/// For whoever watches a match: whom, and what the buttons do.
fn watched(
    mut commands: Commands,
    (game, session, settings, menu): (Res<Game>, Res<Session>, Res<Settings>, Res<Menu>),
    (controls, labels, fonts): (Res<Controls>, Res<crate::binds::Labels>, Res<Fonts>),
    mut shown: Local<Option<(El, Entity)>>,
) {
    let page = in_match(&session).filter(|_| game.onlooker && !menu.open).map(|room| {
        let names = Names::new(&controls, &settings, &labels);
        let who = room.players.iter().find(|p| Some(p.id) == game.spectates);
        let mut strip = line(16.0).fill(PANEL.with_alpha(0.9)).edge(ACCENT);
        (strip.node.padding, strip.node.border) = (UiRect::axes(px(20), px(6)), UiRect::left(px(6)));
        strip = match who {
            Some(p) => strip.kids([
                medium("Watching", 24.0, DIM),
                dot(20.0, print(PLAYER_COLORS[usize::from(p.color) % PLAYER_COLORS.len()].1)),
                bold(&p.name, 30.0, CREAM),
            ]),
            None => strip.kids([medium("The match is about to begin", 24.0, CREAM)]),
        };
        let others = if game.world.is_cut_up() { session.runners.len() } else { session.remotes.len() };
        let more = who.is_some() && others > 1;
        strip = strip.kids(more.then(|| medium(format!("{} The next one", names.hint(Action::Camera)), 21.0, DIM)));
        strip = strip.kids([medium(format!("{} Menu", names.menu()), 21.0, DIM)]);
        let full = Node { position_type: PositionType::Absolute, width: percent(100), bottom: px(34), justify_content: JustifyContent::Center, ..default() };
        El::new(full).kids([strip])
    });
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

/// Whoever is done can watch the others: `Action::Camera` goes from one to the next, and back.
fn spectate(session: Res<Session>, controls: Res<Controls>, time: Res<Time<Real>>, mut game: ResMut<Game>, mut lingers: Local<f32>) {
    if game.world.is_cut_up() {
        // See `highway::watch`.
        return;
    }
    let still = |game: &Game| -> Vec<u8> {
        let Some(room) = in_match(&session) else { return vec![] };
        if game.onlooker {
            // First of all those who still play.
            let plays = |p: &&crate::net::Player| p.result.is_none() && game.world.putt.is_none_or(|r| usize::from(p.card.holes) <= r.hole);
            let there = |id: &u8| session.remotes.iter().any(|r| r.id == *id);
            let playing: Vec<u8> = room.players.iter().filter(plays).map(|p| p.id).filter(there).collect();
            return if playing.is_empty() { session.remotes.iter().map(|r| r.id).collect() } else { playing };
        }
        let Some(round) = &game.world.putt else { return vec![] };
        let free = round.done && (round.watching || game.world.phase == Phase::Done) && game.ending().is_none();
        let plays = |id: u8| room.players.iter().any(|p| p.id == id && usize::from(p.card.holes) <= round.hole);
        session.remotes.iter().map(|r| r.id).filter(|id| free && plays(*id)).collect()
    };
    let who = still(&game);
    let over = game.world.phase == Phase::Done;
    // For a moment longer with somebody who has just made it.
    let gone = game.spectates.is_some_and(|id| !who.contains(&id) && session.remotes.iter().any(|r| r.id == id));
    *lingers = if gone && game.onlooker { *lingers + time.delta_secs() } else { 0.0 };
    let mut now = game.spectates.filter(|id| who.contains(id) || (0.0..LINGER).contains(&*lingers) && *lingers > 0.0);
    if !who.is_empty() {
        if controls.newly(Action::Camera) && !game.hands_off {
            let after = now.map_or(0, |id| who.iter().position(|w| *w == id).map_or(0, |i| i + 1));
            now = who.get(after).copied();
            *lingers = 0.0;
        }
        // There is nothing left to do on foot after the last hole.
        if over && now.is_none() {
            now = who.first().copied();
        }
    }
    let road = game.world.road;
    // On the road the camera goes along as it does behind our own car: see `net::onlook`.
    let putts = game.world.putt.is_some();
    let shot = now.filter(|_| putts).and_then(|id| session.remotes.iter().find(|r| r.id == id)).map(|r| {
        let hole = putt::hole_at(r.car.s);
        let (sin, cos) = (r.yaw + r.drift).sin_cos();
        let spot = |ahead: f32, up: f32| {
            let floor = hole.floor(r.car.x, r.car.s).max(0.0);
            at(road, r.car.x + sin * ahead, floor + up, r.car.s + cos * ahead)
        };
        (r.id, spot(-8.0, 5.0), spot(5.0, 0.4))
    });
    let share = 1.0 - (-7.0 * time.delta_secs()).exp();
    let shot = shot.map(|(id, eye, aim)| match game.spectated {
        // The camera takes a moment to come round.
        Some((old, was, looked)) if old == id && was.distance(eye) < 25.0 => (id, was.lerp(eye, share), looked.lerp(aim, share)),
        _ => (id, eye, aim),
    });
    if game.spectates != now || game.spectated != shot {
        (game.spectates, game.spectated) = (now, shot);
    }
}
