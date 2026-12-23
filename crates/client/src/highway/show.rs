//! What a run shows: the score as it climbs, and at the end what it was worth.
//!
//! The road has to stay free. So there is one number up in the sky, with what it is
//! multiplied by and how long that lasts right under it, and one short line for the latest
//! points. The rest of the ordinary display is hidden, see `hud::Ordinary`.

use bevy::{prelude::*, text::FontSize};
use sim::{COMBO_SECONDS, Event, HALF_ROAD, cutup::{MOST_TIMES, Run, STEP}};

use super::{ROAD, watch};
use crate::{
    Game,
    audio::GameEvent,
    binds::{Action, Labels, Names},
    clips::Told,
    finale::thousands,
    hud::{ACCENT, CREAM, DIM, EMPTY, PANEL},
    input::{Controls, Device},
    menu::{Menu, ui::INK},
    prompts::{Marked, Style},
    net::Session,
    scene::Draw,
    settings::Settings,
    track::at,
};

/// So many points of a run are worth one style point.
const STYLE: u32 = 5;
/// Seconds after the crash until the card comes in, and until it stands.
const CARD: (f32, f32) = (0.45, 0.75);
/// Buttons that may have been held as it happened count from here on.
pub const AGAIN: f32 = 0.35;
/// The latest points stay this long, and more of them within that time are added up.
const FEED: f32 = 1.3;

/// How a run ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wreck {
    /// Real seconds since then.
    pub age: f32,
    points: u32,
    /// The best one before it, if it counts.
    before: Option<u32>,
    style: u32,
    /// The match ended, and not the run.
    late: bool,
}

impl Wreck {
    /// Saves what there is to save at once, so that quitting loses nothing. `best`: of the runs
    /// before it in a match, which start anywhere and so are nothing to compare with those alone.
    pub fn new(w: &sim::World, settings: &mut Settings, counts: bool, best: Option<u32>) -> Self {
        let points = w.points();
        let before = counts.then_some(best.unwrap_or(settings.cut_up_best));
        let style = if counts { points / STYLE } else { 0 };
        if counts {
            if best.is_none() {
                settings.cut_up_best = settings.cut_up_best.max(points);
            }
            settings.style_points = settings.style_points.saturating_add(style);
        }
        Self { age: 0.0, points, before, style, late: best.is_some() && w.crashes == 0 }
    }
}

/// How fast time goes by after the crash. It ends in a still picture.
pub fn pace(age: f32) -> f32 {
    let t = ((age - 1.2) / 3.0).clamp(0.0, 1.0);
    0.26 * (1.0 - t * t * (3.0 - 2.0 * t))
}

/// Where the camera is on the road, as `x` and `s`.
fn stand(car: &sim::Car, age: f32) -> (f32, f32) {
    // From the side with more room.
    let side = if car.x > 0.0 { -1.0 } else { 1.0 };
    let turn = 0.35 + 0.75 * (1.0 - (-age * 0.7).exp());
    ((car.x + side * turn.sin() * 7.5).clamp(-HALF_ROAD + 0.6, HALF_ROAD - 0.6), car.s - turn.cos() * 7.5)
}

/// The traffic goes on after a crash, and nobody may drive through the picture.
pub fn in_the_way(game: &Game, b: &sim::Body, wreck: bool) -> bool {
    let Some(end) = game.wreck.filter(|_| game.spectates.is_none()) else { return false };
    let car = &game.world.car;
    let eye = stand(car, end.age);
    // What was hit is part of the picture, unless the camera would be inside of it.
    let reach = if wreck { 3 } else { 8 };
    (0..=reach).any(|i| {
        let t = i as f32 / 10.0;
        let (x, s) = (eye.0 + (car.x - eye.0) * t, eye.1 + (car.s - eye.1) * t);
        (x - b.x).abs() < b.half_width + 0.8 && (s - b.s).abs() < b.half_length + 1.2
    })
}

/// The camera leaves its place behind the car and comes round to its side.
pub fn shot(game: &Game, age: f32, last: (Vec3, Vec3, f32)) -> (Vec3, Vec3, f32) {
    let car = &game.world.car;
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (x, s) = stand(car, age);
    let eye = at(ROAD, x, 1.9, s);
    let to = at(ROAD, car.x, 0.8, car.s);
    // The card is on the right, so the car goes to the left of the middle.
    let right = (to - eye).cross(Vec3::Y).normalize_or_zero();
    let aim = to + right * 2.1;
    let t = ease((age / 0.7).min(1.0));
    (last.0.lerp(eye, t), last.1.lerp(aim, t), last.2 + (50.0 - last.2) * t)
}

#[derive(Component, Clone, Copy, PartialEq)]
enum Label {
    Score,
    Times,
    Latest,
}

#[derive(Component)]
struct Dash;
/// The multiplier and all that belongs to it.
#[derive(Component)]
struct Combo;
#[derive(Component)]
struct Left;
/// One of the steps to the next multiplier.
#[derive(Component)]
struct Pip(u32);
/// The card at the end.
#[derive(Component)]
struct Card;
#[derive(Component)]
struct Counting;

/// The points as they are shown, which run after the real ones, and what the last were for.
#[derive(Resource, Default)]
struct Feed {
    shown: f32,
    combo: u32,
    /// Added up, what for, and how long that has been up.
    latest: (f32, &'static str, f32),
    /// How much bigger the number is for a moment.
    pop: f32,
    /// The best one was passed in this run.
    beaten: bool,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Feed>()
        .add_systems(Startup, setup)
        .add_systems(Update, (hear, draw, card, rise).chain().after(Draw).in_set(Told));
}

struct Fonts {
    bold: Handle<Font>,
    medium: Handle<Font>,
}

impl Fonts {
    fn new(assets: &AssetServer) -> Self {
        Self {
            bold: assets.load("embedded://zoomer/fonts/Kanit-BoldItalic.ttf"),
            medium: assets.load("embedded://zoomer/fonts/Kanit-MediumItalic.ttf"),
        }
    }

    fn write(&self, text: impl ToString, heavy: bool, size: f32, color: Color) -> (Text, TextFont, TextColor) {
        let font = if heavy { &self.bold } else { &self.medium };
        (Text::new(text.to_string()), TextFont { font: font.clone().into(), font_size: FontSize::Px(size), ..default() }, TextColor(color))
    }
}

fn shadow(size: f32) -> TextShadow {
    TextShadow { offset: Vec2::splat(size), color: Color::srgb(0.14, 0.11, 0.23) }
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    let fonts = Fonts::new(&assets);
    let top = Node {
        position_type: PositionType::Absolute,
        top: px(6),
        width: percent(100),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        ..default()
    };
    commands.spawn((Dash, top, Visibility::Hidden)).with_children(|all| {
        all.spawn((Label::Score, fonts.write("0", true, 76.0, CREAM), shadow(4.0), UiTransform::default()));
        all.spawn((
            Combo,
            Node { align_items: AlignItems::Center, column_gap: px(12), margin: UiRect::top(px(-14)), padding: UiRect::axes(px(14), px(0)), ..default() },
            BackgroundColor(PANEL),
        ))
        .with_children(|row| {
            // As wide as the widest, so that nothing moves.
            row.spawn(Node { width: px(58), justify_content: JustifyContent::Center, ..default() })
                .with_children(|it| _ = it.spawn((Label::Times, fonts.write("", true, 34.0, ACCENT))));
            row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(5), ..default() }).with_children(|it| {
                it.spawn(Node { column_gap: px(5), ..default() }).with_children(|pips| {
                    for i in 0..STEP {
                        pips.spawn((Pip(i), Node { width: px(41), height: px(7), ..default() }, BackgroundColor(EMPTY)));
                    }
                });
                it.spawn((Node { width: px(179), height: px(5), ..default() }, BackgroundColor(EMPTY)))
                    .with_children(|bar| _ = bar.spawn((Left, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(CREAM))));
            });
        });
        all.spawn((Label::Latest, fonts.write("", true, 28.0, CREAM), shadow(2.5)));
    });
}

/// Puts what happened into one line.
fn hear(
    time: Res<Time<Real>>,
    game: Res<Game>,
    settings: Res<Settings>,
    session: Res<Session>,
    mut events: MessageReader<GameEvent>,
    mut feed: ResMut<Feed>,
) {
    let w = &game.world;
    if !w.is_cut_up() {
        events.clear();
        return;
    }
    let dt = time.delta_secs().min(0.05);
    let points = w.points() as f32;
    if points < feed.shown {
        *feed = default();
    }
    let feed = &mut *feed;
    feed.latest.2 += dt;
    feed.pop = (feed.pop - dt * 5.0).max(0.0);
    // Quick, but one sees it run.
    feed.shown += (points - feed.shown) * (1.0 - (-dt * 11.0).exp());
    if points - feed.shown < 0.5 {
        feed.shown = points;
    }
    for GameEvent(event) in events.read() {
        let (points, what) = match *event {
            Event::Threaded(points) => (points, "THREADED"),
            Event::CutUp(left, tight, points) => (points, if tight { "SQUEEZED IN" } else if left < 0.4 { "LAST SECOND" } else { "CUT UP" }),
            Event::NearMiss(gap, points) => (points, if gap < 0.45 { "PAINT TO PAINT" } else { "CLOSE" }),
            Event::Overtook(points) => (points, "FLYING BY"),
            Event::Bump(_) | Event::Scrape if feed.combo >= STEP && w.combo == 0 => {
                feed.latest = (0.0, "SCRAPED", 0.0);
                continue;
            }
            _ => continue,
        };
        let goes_on = feed.latest.2 < FEED && feed.latest.0 > 0.0;
        let sum = points + if goes_on { feed.latest.0 } else { 0.0 };
        // Merely fast is the least there is to say.
        let what = if goes_on && what == "FLYING BY" { feed.latest.1 } else { what };
        feed.latest = (sum, what, 0.0);
        feed.pop = feed.pop.max((points / 900.0).clamp(0.25, 1.0));
    }
    feed.combo = w.combo;
    let best = if w.is_guided() { session.own_best() } else { settings.cut_up_best };
    if !feed.beaten && best > 0 && w.points() > best && w.phase == sim::Phase::Playing {
        (feed.beaten, feed.latest) = (true, (0.0, "NEW BEST", -1.2));
    }
}

fn draw(
    game: Res<Game>,
    menu: Res<Menu>,
    feed: Res<Feed>,
    mut dash: Single<&mut Visibility, With<Dash>>,
    mut labels: Query<(&Label, &mut Text, &mut TextColor, Option<&mut UiTransform>)>,
    mut combo: Single<&mut BackgroundColor, (With<Combo>, Without<Pip>)>,
    mut pips: Query<(&Pip, &mut BackgroundColor), Without<Combo>>,
    mut left: Single<&mut Node, With<Left>>,
) {
    let w = &game.world;
    // In a match it begins with a look at everybody.
    let on = w.is_cut_up() && !menu.open && game.wreck.is_none() && w.phase == sim::Phase::Playing;
    dash.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    if !on {
        return;
    }
    let times = Run::times(w.combo);
    for (label, mut text, mut color, scale) in &mut labels {
        let (new, ink) = match label {
            Label::Score => (thousands(feed.shown as u32), CREAM),
            Label::Times => (format!("x{times}"), if times > 1 { ACCENT } else { DIM }),
            Label::Latest => {
                let (points, what, age) = feed.latest;
                let ink = if what == "NEW BEST" { ACCENT } else { CREAM };
                // Goes without blinking.
                let ink = ink.with_alpha(((FEED - age) / 0.3).clamp(0.0, 1.0));
                match what {
                    _ if age > FEED => (String::new(), ink),
                    _ if points > 0.0 => (format!("+{}  {what}", thousands(points as u32)), ink),
                    _ => (what.into(), ink),
                }
            }
        };
        if text.0 != new {
            text.0 = new;
        }
        color.set_if_neq(TextColor(ink));
        if let Some(mut scale) = scale {
            scale.set_if_neq(UiTransform::from_scale(Vec2::splat(1.0 + 0.10 * feed.pop)));
        }
    }
    combo.set_if_neq(BackgroundColor(PANEL));
    let full = if times == MOST_TIMES { STEP } else { w.combo % STEP };
    for (pip, mut color) in &mut pips {
        color.set_if_neq(BackgroundColor(if pip.0 < full { ACCENT } else { EMPTY }));
    }
    // In steps of a pixel or so, as any change makes the whole page get laid out again.
    let share = if w.combo > 0 { (w.combo_left / COMBO_SECONDS).clamp(0.0, 1.0) } else { 0.0 };
    let width = percent((share * 60.0).ceil() / 60.0 * 100.0);
    if left.width != width {
        left.width = width;
    }
}

/// Puts the card up when a run is over, and takes it away when the next one begins.
fn card(
    mut commands: Commands,
    game: Res<Game>,
    menu: Res<Menu>,
    session: Res<Session>,
    settings: Res<Settings>,
    controls: Res<Controls>,
    key_names: Res<Labels>,
    assets: Res<AssetServer>,
    old: Query<Entity, With<Card>>,
) {
    let wreck = game.wreck.filter(|it| it.age >= CARD.0 && !menu.open && game.spectates.is_none());
    let Some(wreck) = wreck else {
        old.iter().for_each(|e| commands.entity(e).despawn());
        return;
    };
    let (w, Some(run)) = (&game.world, game.world.cut) else { return };
    if !old.is_empty() {
        return;
    }
    let fonts = Fonts::new(&assets);
    let names = Names::new(&controls, &settings, &key_names);
    let (confirm, again) = (names.confirm(), names.one(Action::Again));
    let hint = match (controls.device, again) {
        _ if wreck.late => "That was the last one".into(),
        _ if w.is_guided() => {
            let others = session.runners.iter().any(|r| r.going);
            let watch = names.one(Action::Camera).filter(|_| others).map_or(String::new(), |key| format!("      {key} to watch"));
            format!("{} to go again{watch}", watch::again(&names))
        }
        (Device::Keyboard, Some(key)) => format!("{key} or {confirm} to go again      {} for the menu", names.menu()),
        _ => format!("{confirm} to go again      {} for the menu", names.menu()),
    };
    const HEADLINES: [&str; 5] = ["WRECKED", "OUT OF ROOM", "THAT WAS A TRUCK", "NO GAP THERE", "CALL A TOW"];
    // Only true if it was one.
    let truck = w.traffic.vehicles.iter().enumerate().any(|(i, v)| {
        v.kind == sim::Kind::Truck && w.vehicle(i).is_some_and(|b| (b.s - w.car.s).abs() < 14.0 && (b.x - w.car.x).abs() < 3.6)
    });
    let pick = if truck { 2 } else { [0, 1, 3, 4][wreck.points as usize % 4] };
    let headline = if wreck.late { "TIME'S UP" } else { HEADLINES[pick] };
    let (new, compared) = match wreck.before {
        _ if game.is_watching() => (false, format!("{}'s run", game.shows().unwrap_or("Somebody"))),
        None => (false, "The computer drove".into()),
        Some(0) => (true, "Your first run".into()),
        Some(best) if wreck.points > best => (true, format!("{} better", thousands(wreck.points - best))),
        Some(best) => (false, format!("Your best is {}", thousands(best))),
    };
    let (minutes, seconds) = (w.clock as u32 / 60, w.clock as u32 % 60);
    let facts = [
        ("Distance", settings.units.course(w.driven_in_run() as f32)),
        ("Time", format!("{minutes}:{seconds:02}")),
        ("Best multiplier", format!("x{}", Run::times(run.best_combo))),
        ("Near misses", thousands(w.near_misses)),
        ("Threaded", thousands(run.threads)),
    ];
    let node = Node {
        position_type: PositionType::Absolute,
        right: px(70),
        // Under the list of everybody in a match.
        top: percent(if w.is_guided() { 23 } else { 17 }),
        width: px(572),
        flex_direction: FlexDirection::Column,
        padding: UiRect::axes(px(26), px(16)),
        border: UiRect::left(px(6)),
        ..default()
    };
    commands.spawn((Card, node, BackgroundColor(PANEL), BorderColor::all(ACCENT), UiTransform::default())).with_children(|all| {
        all.spawn(fonts.write(headline, true, 36.0, CREAM));
        // Its line is much taller than its digits.
        let tight = Node { margin: UiRect::new(px(0), px(0), px(-20), px(-14)), ..default() };
        all.spawn((Counting, fonts.write("0", true, 98.0, CREAM), shadow(4.0), tight));
        all.spawn(Node { align_items: AlignItems::Center, column_gap: px(14), ..default() }).with_children(|row| {
            if new {
                row.spawn((Node { padding: UiRect::axes(px(10), px(1)), ..default() }, BackgroundColor(ACCENT)))
                    .with_children(|chip| _ = chip.spawn(fonts.write("NEW BEST", true, 28.0, INK)));
            }
            row.spawn(fonts.write(compared, new, 26.0, if new { ACCENT } else { CREAM }));
        });
        let rule = || (Node { width: percent(100), height: px(2), margin: UiRect::vertical(px(12)), ..default() }, BackgroundColor(EMPTY));
        all.spawn(rule());
        for (name, value) in facts {
            all.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|row| {
                row.spawn(fonts.write(name, false, 23.0, DIM));
                row.spawn(fonts.write(value, true, 23.0, CREAM));
            });
        }
        if wreck.style > 0 {
            all.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|row| {
                row.spawn(fonts.write("For the shop", false, 23.0, DIM));
                row.spawn(fonts.write(format!("+{} style points", thousands(wreck.style)), true, 23.0, ACCENT));
            });
        }
        all.spawn(rule());
        all.spawn(Marked::new(hint, Style { size: 23.0, heavy: false, color: CREAM, shadow: 0.0, center: false, wrap: true }));
    });
}

/// The card slides in, and its number counts up.
fn rise(
    game: Res<Game>,
    mut card: Query<&mut UiTransform, With<Card>>,
    mut count: Query<&mut Text, With<Counting>>,
) {
    let Some(wreck) = game.wreck else { return };
    let ease = |from: f32, to: f32| 1.0 - (1.0 - ((wreck.age - from) / (to - from)).clamp(0.0, 1.0)).powi(3);
    for mut place in &mut card {
        place.set_if_neq(UiTransform::from_translation(Val2::px(700.0 * (1.0 - ease(CARD.0, CARD.1)), 0.0)));
    }
    for mut text in &mut count {
        let new = thousands((wreck.points as f32 * ease(CARD.0, CARD.1 + 0.35)) as u32);
        if text.0 != new {
            text.0 = new;
        }
    }
}
