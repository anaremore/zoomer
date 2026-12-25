//! The display: goals, the clock, how far the ball is on its way, always seen from our own side, and where to look for it.

use bevy::{prelude::*, text::FontSize, time::Real};
use sim::{GO_TICK, Phase, TICK_RATE, tug::{GOAL, LASTS, MIDDLE, Tug, team, way}};

use super::{color, falls, middle};
use crate::{
    Game,
    clips::Told,
    hud::{CREAM, EMPTY, PANEL},
    menu::{Menu, ui::INK},
    scene::{Draw, Eye},
    settings::{Settings, Units},
};

const WIDE: f32 = 460.0;
/// The mark at the edge of the screen: how big, and how far from the middle, as shares of the screen.
const MARK: f32 = 92.0;
const AROUND: Vec2 = Vec2::new(0.34, 0.27);
/// Seconds for which the number of goals is larger after one.
const POPS: f32 = 0.7;

#[derive(Component)]
struct Dash;
#[derive(Component, Clone, Copy, PartialEq)]
enum Label {
    /// Goals, ours and theirs.
    Goals(usize),
    Clock,
    Low,
    /// How far the ball is.
    Far,
}
/// What has the color of a team, ours or theirs, and how much of it.
#[derive(Component)]
struct Side(usize, f32);
/// The ball between the goals.
#[derive(Component)]
struct Pin;
#[derive(Component)]
struct Mark;
/// Goes round the mark.
#[derive(Component)]
struct Needle;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (dash, mark).after(Draw).in_set(Told));
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    let write = |label: Label, heavy: bool, size: f32, color: Color| {
        let name = if heavy { "Kanit-BoldItalic" } else { "Kanit-MediumItalic" };
        let font = assets.load(format!("embedded://zoomer/fonts/{name}.ttf"));
        (label, Text::new(""), TextFont { font: font.into(), font_size: FontSize::Px(size), ..default() }, TextColor(color), TextLayout::no_wrap())
    };
    let middle = Node { align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    let top = Node { position_type: PositionType::Absolute, top: px(14), width: percent(100), justify_content: JustifyContent::Center, ..default() };
    commands.spawn((Dash, top, Visibility::Hidden)).with_children(|all| {
        let paper = Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::axes(px(18), px(8)), row_gap: px(6), ..default() };
        all.spawn((paper, BackgroundColor(PANEL))).with_children(|all| {
            all.spawn(Node { width: px(WIDE), justify_content: JustifyContent::SpaceBetween, ..middle.clone() }).with_children(|row| {
                let box_ = |row: &mut ChildSpawnerCommands, i: usize| {
                    let node = Node { width: px(64), height: px(50), ..middle.clone() };
                    row.spawn((Side(i, 1.0), node, BackgroundColor(CREAM), UiTransform::default())).with_children(|b| _ = b.spawn(write(Label::Goals(i), true, 42.0, INK)));
                };
                let name = |row: &mut ChildSpawnerCommands, text: &str| {
                    row.spawn(Node { width: px(72), ..middle.clone() }).with_children(|b| _ = b.spawn(write(Label::Low, false, 22.0, CREAM)).remove::<Label>().insert(Text::new(text)));
                };
                box_(row, 0);
                name(row, "YOU");
                // As wide as its longest text, so nothing moves.
                row.spawn(Node { width: px(170), ..middle.clone() }).with_children(|b| _ = b.spawn(write(Label::Clock, true, 38.0, CREAM)));
                name(row, "THEM");
                box_(row, 1);
            });
            all.spawn((Node { width: px(WIDE), height: px(12), ..default() }, BackgroundColor(EMPTY))).with_children(|bar| {
                for i in 0..2 {
                    bar.spawn((Side(i, 0.55), Node { width: percent(50), height: percent(100), ..default() }, BackgroundColor(EMPTY)));
                }
                let across = |left: Val, wide: f32, high: f32| Node { position_type: PositionType::Absolute, left, top: px(6.0 - high / 2.0), width: px(wide), height: px(high), margin: UiRect::left(px(-wide / 2.0)), ..default() };
                bar.spawn((across(percent(50), 4.0, 20.0), BackgroundColor(CREAM)));
                bar.spawn((Pin, Node { border: UiRect::all(px(4)), border_radius: BorderRadius::MAX, ..across(percent(50), 28.0, 28.0) }, BackgroundColor(CREAM), BorderColor::all(PANEL.with_alpha(1.0))));
            });
            all.spawn(Node { height: px(27), ..middle.clone() }).with_children(|b| _ = b.spawn(write(Label::Low, false, 21.0, CREAM)));
        });
    });

    let node = Node { position_type: PositionType::Absolute, flex_direction: FlexDirection::Column, align_items: AlignItems::Center, width: px(MARK), ..default() };
    commands.spawn((Mark, node, Visibility::Hidden)).with_children(|all| {
        let round = |size: f32, border: f32| Node {
            position_type: PositionType::Absolute,
            left: px((MARK - size) / 2.0),
            top: px((MARK - size) / 2.0),
            width: px(size),
            height: px(size),
            border: UiRect::all(px(border)),
            border_radius: BorderRadius::MAX,
            ..default()
        };
        all.spawn(Node { width: px(MARK), height: px(MARK), ..default() }).with_children(|all| {
            all.spawn((Needle, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }, UiTransform::default())).with_children(|needle| {
                // A square standing on its corner. The disc hides all of it but the tip.
                let tip = Node { position_type: PositionType::Absolute, left: px(MARK / 2.0 - 15.0), top: px(7), width: px(30), height: px(30), ..default() };
                needle.spawn((tip, BackgroundColor(CREAM), UiTransform::from_rotation(Rot2::degrees(45.0))));
            });
            all.spawn((round(62.0, 4.0), BackgroundColor(PANEL.with_alpha(1.0)), BorderColor::all(CREAM)));
            all.spawn((round(30.0, 0.0), BackgroundColor(CREAM)));
        });
        all.spawn((Node { padding: UiRect::axes(px(8), px(0)), ..default() }, BackgroundColor(PANEL))).with_children(|b| _ = b.spawn(write(Label::Far, false, 21.0, CREAM)));
    });
}

fn clock(tug: &Tug, tick: u32) -> String {
    // It stands at the full time until play begins.
    let left = tug.left(tick.max(GO_TICK), GO_TICK);
    if tug.game.over.is_some() {
        "FULL TIME".into()
    } else if left > 0.0 {
        let left = (left.ceil() as u32).min(LASTS / TICK_RATE);
        format!("{}:{:02}", left / 60, left % 60)
    } else {
        "LAST BALL".into()
    }
}

/// How it goes, or what to know right now.
fn low(tug: &Tug, (me, tick): (usize, u32), units: Units) -> String {
    if let Some(left) = falls(tug, tick) {
        let far = (tug.shown().s - MIDDLE) * way(me);
        let place = if far.abs() < 1.0 { "" } else if far > 0.0 { ", in their half" } else { ", in your half" };
        return format!("Next ball in {:.0}{place}", left.ceil());
    }
    let far = (tug.shown().s - MIDDLE) * way(me);
    let level = tug.game.goals[0] == tug.game.goals[1];
    let whose = if far > 0.0 { "their" } else { "your" };
    if tug.game.help[team(me)] > 10 && tick < GO_TICK + 8 * TICK_RATE {
        "Alone against two, you push twice as hard".into()
    } else if level && tug.left(tick, GO_TICK) < 20.0 {
        format!("Level: it loses in {whose} half")
    } else if far.abs() < 5.0 {
        "In the middle".into()
    } else {
        format!("{} into {whose} half", units.distance(far.abs()))
    }
}

fn dash(
    (game, menu, settings, time): (Res<Game>, Res<Menu>, Res<Settings>, Res<Time<Real>>),
    mut dash: Single<&mut Visibility, With<Dash>>,
    mut labels: Query<(&Label, &mut Text)>,
    mut sides: Query<(&Side, &mut BackgroundColor, Option<&mut UiTransform>)>,
    mut pin: Single<&mut Node, With<Pin>>,
    (mut said, mut was): (Local<f32>, Local<[(u8, f32); 2]>),
) {
    let w = &game.world;
    let tug = w.tug.as_ref().filter(|_| !menu.open && game.intro().is_none() && !game.film.is_rolling() && matches!(w.phase, Phase::Ready(_) | Phase::Playing));
    dash.set_if_neq(if tug.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    let Some(tug) = tug else { return };
    let (me, now) = (usize::from(w.me), time.elapsed_secs());
    let goals = [tug.game.goals[team(me)], tug.game.goals[1 - team(me)]];
    // Any change lays the page out again, so numbers only change now and then, but a goal at once.
    let news = (0..2).any(|i| was[i].0 != goals[i]);
    if news || now > *said + 0.25 || now < *said {
        *said = now;
        for (label, mut text) in &mut labels {
            let new = match *label {
                Label::Goals(i) => goals[i].to_string(),
                Label::Clock => clock(tug, w.tick),
                Label::Low => low(tug, (me, w.tick), settings.units),
                Label::Far => continue,
            };
            if text.0 != new {
                text.0 = new;
            }
        }
    }
    for i in 0..2 {
        if was[i].0 != goals[i] {
            // Not for those that were there when we came.
            was[i] = (goals[i], if goals[i] > was[i].0 && tug.lately.is_some() || tug.game.over.is_some() { now } else { -9.0 });
        }
    }
    for (side, mut back, turn) in &mut sides {
        let whose = color(me + side.0);
        back.set_if_neq(BackgroundColor(whose.mix(&EMPTY, 1.0 - side.1)));
        if let Some(mut turn) = turn {
            let t = ((now - was[side.0].1) / POPS).clamp(0.0, 1.0);
            turn.set_if_neq(UiTransform::from_scale(Vec2::splat(1.0 + 0.5 * (t * std::f32::consts::PI).sin() * (1.0 - t))));
        }
    }
    let share = 0.5 + (tug.shown().s - MIDDLE) * way(me) / (2.0 * GOAL);
    let left = percent((share.clamp(0.0, 1.0) * 200.0).round() / 2.0);
    if pin.left != left {
        pin.left = left;
    }
}

/// Points at the ball, or where it comes down, while that is out of the picture: up is ahead, down is behind.
fn mark(
    (game, menu, settings, scale): (Res<Game>, Res<Menu>, Res<Settings>, Res<UiScale>),
    eye: Single<(&Camera, &Transform), With<Eye>>,
    mark: Single<(&mut Visibility, &mut Node), With<Mark>>,
    mut needle: Single<&mut UiTransform, With<Needle>>,
    mut labels: Query<(&Label, &mut Text)>,
) {
    let w = &game.world;
    let ((camera, eye), (mut seen, mut node)) = (*eye, mark.into_inner());
    let plays = w.phase == Phase::Playing && !menu.open && !game.film.is_rolling() && game.ending().is_none();
    let spot = w.tug.as_ref().filter(|t| plays && t.game.over.is_none()).and_then(|tug| {
        let ball = middle(w)? - Vec3::Y * tug.height(w.tick as f32);
        let size = camera.logical_viewport_size()? / scale.0;
        let there = eye.compute_affine().inverse().transform_point3(ball);
        let from = (tug.shown().x - w.car.x).hypot(tug.shown().s - w.car.s);
        // Right beside us nobody has to be told.
        let shown = camera.world_to_viewport(&GlobalTransform::from(*eye), ball).is_ok_and(|p| {
            let p = p / scale.0;
            there.z < 0.0 && p.x > 0.0 && p.x < size.x && p.y > 0.0 && p.y < size.y
        });
        (!shown && from > 9.0).then(|| (there.x.atan2(-there.z), size, from))
    });
    seen.set_if_neq(if spot.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    let Some((angle, size, far)) = spot else { return };
    let place = size * (0.5 + Vec2::new(angle.sin(), -angle.cos()) * AROUND) - MARK / 2.0;
    let (left, top) = (px(place.x.round()), px(place.y.round()));
    if (node.left, node.top) != (left, top) {
        (node.left, node.top) = (left, top);
    }
    needle.set_if_neq(UiTransform::from_rotation(Rot2::radians(angle)));
    for (_, mut text) in labels.iter_mut().filter(|l| *l.0 == Label::Far) {
        let new = settings.units.distance((far / 5.0).round() * 5.0);
        if text.0 != new {
            text.0 = new;
        }
    }
}
