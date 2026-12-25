//! The display: where they are, how full the bar is, and what to do about it.

use bevy::{prelude::*, text::FontSize};
use sim::{GO_TICK, HALF_ROAD, Phase, TICK_RATE, chase::{BAGS, Ending, PULL_UP, SPIKES_AT, VAN_X}};

use super::Round;
use crate::{
    Game,
    binds::{Action, Names},
    clips::Told,
    hud::{ACCENT, CREAM, DIM, EMPTY, PANEL, PINK},
    hurry::{self, clock},
    menu::{
        Menu,
        pages::player_color,
        ui::{El, Fonts, bold, column, dot, line, medium, spring},
    },
    net::Session,
    scene::Draw,
    settings::{Settings, Units},
};

#[derive(Component)]
struct Dash;
#[derive(Component, Clone, Copy, PartialEq)]
enum Label {
    /// Where they are.
    Top,
    /// Where to go.
    Low,
}
/// How far the arrest is.
#[derive(Component)]
struct Fill;
/// One of the bags that are still in the trunk.
#[derive(Component)]
struct Bag(u8);

const WIDE: f32 = 440.0;
/// How tall the line with the clock is.
const CLOCK: f32 = 38.0;
const BAG: Color = Color::srgb(0.95, 0.78, 0.35);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (dash, standings).after(Draw).in_set(Told));
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    let write = |heavy: bool, size: f32, color: Color| {
        let name = if heavy { "Kanit-BoldItalic" } else { "Kanit-MediumItalic" };
        let font = assets.load(format!("embedded://zoomer/fonts/{name}.ttf"));
        (Text::new(""), TextFont { font: font.into(), font_size: FontSize::Px(size), ..default() }, TextColor(color), TextLayout::no_wrap())
    };
    let top = Node {
        position_type: PositionType::Absolute,
        top: px(14),
        width: percent(100),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        ..default()
    };
    commands.spawn((Dash, top, Visibility::Hidden)).with_children(|all| {
        let paper = Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::axes(px(20), px(6)),
            row_gap: px(5),
            min_width: px(WIDE + 40.0),
            ..default()
        };
        all.spawn((paper, BackgroundColor(PANEL))).with_children(|all| {
            all.spawn((Label::Top, write(true, 34.0, CREAM)));
            all.spawn(Node { align_items: AlignItems::Center, column_gap: px(10), width: px(WIDE), ..default() }).with_children(|row| {
                row.spawn(write(true, 20.0, PINK)).insert(Text::new("BUST"));
                row.spawn((Node { flex_grow: 1.0, height: px(16), ..default() }, BackgroundColor(EMPTY)))
                    .with_children(|bar| _ = bar.spawn((Fill, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(PINK))));
                for i in 0..BAGS {
                    row.spawn((Bag(i), Node { width: px(13), height: px(16), border_radius: BorderRadius::new(px(6), px(6), px(3), px(3)), ..default() }, BackgroundColor(BAG)));
                }
            });
            all.spawn((Label::Low, write(false, 22.0, CREAM)));
        });
    });
}

/// "120 yd ahead".
fn way(from: (f32, f32), to: (f32, f32), units: Units) -> String {
    let far = (to.0 - from.0).hypot(to.1 - from.1);
    let side = if (to.1 - from.1).abs() < 12.0 { "beside you" } else if to.1 > from.1 { "ahead" } else { "behind" };
    // The arrow of the road is the same for everybody, whichever way they face.
    format!("{} {side}", units.distance((far / 5.0).round() * 5.0))
}

/// The same for whoever goes back down the road: what is ahead of the hood.
fn seen_from(round: &Round, to: (f32, f32), units: Units) -> String {
    let (w, here) = (&round.game.world, round.here());
    let back = w.foot.map_or(w.car.heading(), |f| f.yaw).cos() < 0.0;
    let to = if back { (to.0, 2.0 * here.1 - to.1) } else { to };
    way(here, to, units)
}

fn lines(round: &Round, units: Units) -> [String; 2] {
    let chase = round.chase;
    let van = |s: f32| seen_from(round, (VAN_X, s), units);
    if round.robber {
        let near = round.nearest().map_or(String::new(), |far| units.distance(far));
        let top = match round.unknown() {
            Some(left) => format!("NOBODY KNOWS THIS CAR  {left}"),
            None if !chase.in_sight => "THEY LOST YOU".into(),
            None => format!("POLICE {near}"),
        };
        let low = match chase.van {
            Some(s) => format!("Your van: {}", van(s)),
            None => format!("Your van comes in {}", clock(round.van_in())),
        };
        return [top, low];
    }
    if round.game.onlooker {
        let low = if chase.van.is_some() { "The van is waiting".into() } else { format!("The van comes in {}", clock(round.van_in())) };
        return [format!("{} RUNS", round.name().to_uppercase()), low];
    }
    let (place, now) = round.target();
    let top = match round.unknown() {
        Some(_) => "THEY SWAPPED CARS".into(),
        None if now => format!("ROBBER {}", seen_from(round, place, units)),
        None => format!("LAST SEEN {}", seen_from(round, place, units)),
    };
    let low = match chase.van {
        Some(s) => format!("Their van: {}", van(s)),
        None => format!("Their van comes in {}", clock(round.van_in())),
    };
    [top, low]
}

fn dash(
    (game, session, menu, settings): (Res<Game>, Res<Session>, Res<Menu>, Res<Settings>),
    mut dash: Single<&mut Visibility, With<Dash>>,
    mut labels: Query<(&Label, &mut Text)>,
    mut fill: Single<&mut Node, With<Fill>>,
    mut bags: Query<(&Bag, &mut BackgroundColor)>,
    mut said: Local<f32>,
    time: Res<Time<Real>>,
) {
    let round = Round::of(&game, &session).filter(|r| !menu.open && game.intro().is_none() && r.chase.ending.is_none());
    dash.set_if_neq(if round.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    let Some(round) = round else { return };
    // Any change lays the page out again, so numbers only change now and then.
    let now = time.elapsed_secs();
    if now > *said + 0.25 || now < *said {
        *said = now;
        let lines = lines(&round, settings.units);
        for (label, mut text) in &mut labels {
            let new = &lines[usize::from(*label == Label::Low)];
            if text.0 != *new {
                text.0.clone_from(new);
            }
        }
    }
    let width = percent((round.chase.bar * 80.0).ceil() / 80.0 * 100.0);
    if fill.width != width {
        fill.width = width;
    }
    for (bag, mut color) in &mut bags {
        color.set_if_neq(BackgroundColor(if bag.0 < round.chase.bags { BAG } else { EMPTY }));
    }
}

/// The two texts in the middle of the screen, for the display that has them. None leaves what is there.
pub fn announce(game: &Game, session: &Session, names: Names, advice: Option<&str>) -> Option<[Option<String>; 2]> {
    let round = Round::of(game, session).filter(|_| !game.paused)?;
    let (chase, w) = (round.chase, &game.world);
    let spikes = names.one(Action::Lob).filter(|_| !round.robber);
    if let Some(ending) = chase.ending {
        return Some(verdict(&round, ending).map(Some));
    }
    if game.intro().is_some() {
        let heist = round.room.heist.unwrap_or_default();
        let turn = format!("Round {} of {}", heist.round + 1, heist.of);
        return Some(if round.robber {
            [Some("YOU ARE THE ROBBER".into()), Some(format!(
                "{turn}. Five bags of loot are in your trunk.\nKeep moving until your van comes, then pull up beside it.\nStop near the police and you are busted.",
            ))]
        } else {
            let spikes = spikes.map_or(String::new(), |key| format!("\n{key} puts spikes on the road, once a round."));
            [Some(format!("CATCH {}", round.name().to_uppercase())), Some(format!(
                "{turn}. You are the police.\nStop them, and stay close until the bar is full.{spikes}",
            ))]
        });
    }
    if w.phase != Phase::Playing {
        return Some([None, Some(if round.robber { "Run!" } else { "Get them!" }.into())]);
    }
    let detail = match advice {
        Some(advice) => advice.into(),
        None if round.robber => run(&round, names.one(Action::Door)),
        None => hunt(&round, spikes),
    };
    Some([None, Some(detail)])
}

/// What the robber should do now, if it isn't plain.
fn run(round: &Round, door: Option<String>) -> String {
    let (chase, w) = (round.chase, &round.game.world);
    let here = round.here();
    let spikes = chase.spikes.filter(|s| !s.used).map(|s| (s, (s.s - here.1) * w.car.heading().cos().signum()));
    match chase.van {
        _ if chase.bar > 0.15 => "Get away from them!".into(),
        _ if let Some((spikes, far)) = spikes && (0.0..240.0).contains(&far) => {
            // What is on the right of the road is on the left for whoever comes back.
            let left = (spikes.side < 0.0) == (w.car.heading().cos() > 0.0);
            format!("SPIKES! Keep {}", if left { "right" } else { "left" })
        }
        Some(s) if (s - here.1).abs() < 160.0 => {
            let side = if w.car.heading().cos() > 0.0 { "right" } else { "left" };
            let close = (s - here.1).abs() < 16.0 && here.0 > VAN_X - 6.0;
            if close && w.car.speed.abs() > PULL_UP { "Slower!".into() } else { format!("Brake, and pull up on the {side}") }
        }
        None if round.age() < 5 * TICK_RATE => match door {
            Some(key) => format!("Keep moving. {key} gets you out, and another car hides you"),
            None => "Keep moving. Another car hides you for a while".into(),
        },
        _ => String::new(),
    }
}

fn hunt(round: &Round, spikes: Option<String>) -> String {
    let (chase, tick) = (round.chase, round.game.world.tick);
    if chase.bar > 0.1 {
        return "Hold them there!".into();
    }
    match spikes {
        Some(key) if chase.can_spike && chase.in_sight && tick > GO_TICK + SPIKES_AT && round.game.world.foot.is_none() => format!("{key} Spikes in front of them"),
        _ if round.age() < 5 * TICK_RATE => "Box them in, or ram the loot out of them".into(),
        _ => String::new(),
    }
}

/// How it ended, for everybody in their own words.
fn verdict(round: &Round, ending: Ending) -> [String; 2] {
    let (name, bags) = (round.name(), round.chase.bags);
    let loot = match bags {
        0 => "without a single bag".into(),
        1 => "with one bag".into(),
        n => format!("with {n} bags"),
    };
    let (word, what) = match (ending, round.robber) {
        (Ending::Busted, true) => ("BUSTED!", "You have the right to a slower car.".into()),
        (Ending::Busted, false) => ("BUSTED!", format!("{name} wants to speak to a lawyer.")),
        (Ending::Away, true) => ("GOT AWAY!", format!("You are gone, {loot}.")),
        (Ending::Away, false) => ("THEY GOT AWAY!", format!("{name} left in a van, {loot}.")),
        (Ending::Outlasted, true) => ("STILL FREE!", format!("The police go home for dinner. You keep going, {loot}.")),
        (Ending::Outlasted, false) => ("SHIFT IS OVER!", format!("{name} is still out there, {loot}.")),
        (Ending::Gone, _) => ("GONE!", "The robber left the game. That is one way to do it.".into()),
    };
    let mine = round.chase.points[usize::from(round.game.world.me) % sim::PLAYERS];
    let heist = round.room.heist.unwrap_or_default();
    let next = if heist.round + 1 < heist.of { "Hats off, everybody. Next robber, please." } else { "That was the last round." };
    let game = round.game;
    let style = game.world.style + game.purse.total();
    let style = if style >= 1.0 && !game.helped { format!("  +{} style.", crate::finale::thousands(style as u32)) } else { String::new() };
    [word.into(), format!("{what}\n+{mine} points.{style} {next}")]
}

/// Everybody's points, round by round, and the time that is left.
fn standings(
    mut commands: Commands,
    (game, session, menu): (Res<Game>, Res<Session>, Res<Menu>),
    (fonts, time): (Res<Fonts>, Res<Time<Real>>),
    mut looked: Local<(f32, Option<u32>)>,
    mut shown: Local<Option<(El, Entity)>>,
) {
    let round = Round::of(&game, &session).filter(|_| !menu.open && game.intro().is_none());
    let now = time.elapsed_secs();
    let left = super::time_left(&game, &session);
    // The clock goes with its ticks.
    let second = left.map(|left| left.ceil() as u32);
    if round.is_some() && shown.is_some() && now < looked.0 + 0.5 && looked.1 == second {
        return;
    }
    *looked = (now, second);
    let page = round.map(|round| {
        let mut all: Vec<_> = round.room.players.iter().filter(|p| p.playing).collect();
        let slot = |id: u8| if id == round.room.you { round.game.world.me } else { round.session.remotes.iter().find(|r| r.id == id).map_or(255, |r| r.slot) };
        let points = |p: &crate::net::Player| p.best + round.chase.points.get(usize::from(slot(p.id))).map_or(0, |n| u32::from(*n));
        all.sort_by_key(|p| (std::cmp::Reverse(points(p)), p.id));
        let heist = round.room.heist.unwrap_or_default();
        let mut top = line(10.0).kids([medium(format!("Round {} of {}", heist.round + 1, heist.of), 19.0, DIM), spring()]);
        // It stops with the round, and its room stays.
        top = top.kids(left.map(|left| bold(clock(left), 31.0, hurry::ink(left))));
        top.node.min_height = px(CLOCK);
        let rows = all.into_iter().map(|p| {
            let name = El::new(Node { max_width: px(150), overflow: Overflow::clip(), ..default() });
            let size = if p.name.chars().count() > 11 { 15.0 } else { 21.0 };
            let name = name.kids([if p.id == round.room.you { bold(&p.name, size, ACCENT) } else { medium(&p.name, size, CREAM) }]);
            line(10.0)
                .kids([dot(14.0, player_color(p.color)), name])
                .kids((p.id == round.chase.robber).then(|| medium("robber", 16.0, BAG)))
                .kids([spring(), medium(points(p).to_string(), 21.0, CREAM)])
        });
        let mut paper = column(2.0).fill(PANEL).edge(ACCENT).kids([top]).kids(rows);
        (paper.node.padding, paper.node.border, paper.node.width) = (UiRect::axes(px(16), px(8)), UiRect::left(px(6)), px(300));
        (paper.node.position_type, paper.node.right, paper.node.top) = (PositionType::Absolute, px(28), px(24));
        El::new(Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }).kids([paper])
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

const _: () = assert!(VAN_X < HALF_ROAD);
