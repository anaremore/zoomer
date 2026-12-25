//! A sign that something is wrong with how the player's own car obeys, for as long as it is: a silly rule may turn
//! the steering round or take the brakes away. It says what, and lights up when the player runs into it.

use std::f32::consts::{FRAC_PI_4, PI};

use bevy::{prelude::*, text::FontSize};
use sim::{Phase, Twist, Weather};

use crate::{
    Game,
    clips::Told,
    hud::{CREAM, PANEL, PINK},
    input::Controls,
    scene::Draw,
};

/// What drivers have to know while they drive. Everything else a rule does, they see on the road.
#[derive(Clone, Copy, PartialEq)]
enum Hex {
    Steering,
    Brakes,
    Ice,
}

impl Hex {
    fn of(game: &Game) -> Option<Self> {
        let w = &game.world;
        if !matches!(w.phase, Phase::Ready(_) | Phase::Playing) || w.foot.is_some() || game.is_watching() || game.spectates.is_some() {
            return None;
        }
        match w.twist {
            Some(Twist::Mirror) => Some(Self::Steering),
            Some(Twist::NoBrakes) => Some(Self::Brakes),
            _ if game.silly.is_some() && w.weather == Weather::Ice => Some(Self::Ice),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Steering => "STEERING REVERSED",
            Self::Brakes => "NO BRAKES",
            Self::Ice => "BLACK ICE",
        }
    }
}

/// Whether the sign is up, so that nobody else has to say it.
pub fn is_up(game: &Game) -> bool {
    Hex::of(game).is_some()
}

#[derive(Component)]
struct Sign;
#[derive(Component)]
struct Plate;
#[derive(Component, Clone, Copy, PartialEq)]
enum Line {
    What,
    How,
}
/// Two arrow heads on either side, which show where the car really goes: left (-1) or right (1).
#[derive(Component)]
struct Way;
#[derive(Component)]
struct Head(f32);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, show.after(Draw).in_set(Told));
}

/// Below the way to the finish, where the eyes are anyway and there is only sky behind it.
pub fn spawn(commands: &mut Commands, parent: Entity, bold: Handle<Font>, medium: Handle<Font>) {
    let row = Node { position_type: PositionType::Absolute, top: px(82), width: percent(100), justify_content: JustifyContent::Center, ..default() };
    let plate = Node { align_items: AlignItems::Center, column_gap: px(18), padding: UiRect::axes(px(20), px(5)), border: UiRect::all(px(3)), ..default() };
    let ways = |side: f32| {
        let head = move || {
            let edge = Node { width: px(17), height: px(17), border: UiRect::new(px(0), px(5), px(5), px(0)), ..default() };
            // The corner of a square, turned to that side.
            let turn = if side > 0.0 { FRAC_PI_4 } else { PI + FRAC_PI_4 };
            (Head(side), edge, BorderColor::all(CREAM), UiTransform::from_rotation(Rot2::radians(turn)))
        };
        (Way, Node::default(), children![head(), head()])
    };
    let write = |line: Line, font: Handle<Font>, size: f32| {
        (line, Text::new(""), TextFont { font: font.into(), font_size: FontSize::Px(size), ..default() }, TextColor(CREAM), TextLayout::no_wrap())
    };
    let words = Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() };
    commands.spawn((ChildOf(parent), Sign, row, Visibility::Hidden)).with_children(|row| {
        row.spawn((Plate, plate, BackgroundColor(PINK), BorderColor::all(CREAM), UiTransform::default())).with_children(|plate| {
            plate.spawn(ways(-1.0));
            plate.spawn((words, children![write(Line::What, bold, 30.0), write(Line::How, medium, 19.0)]));
            plate.spawn(ways(1.0));
        });
    });
}

#[allow(clippy::type_complexity)]
fn show(
    (game, controls, time): (Res<Game>, Res<Controls>, Res<Time<Real>>),
    mut sign: Single<&mut Visibility, With<Sign>>,
    mut plate: Single<(&mut UiTransform, &mut BackgroundColor), With<Plate>>,
    mut lines: Query<(&Line, &mut Text)>,
    mut ways: Query<&mut Node, With<Way>>,
    mut heads: Query<(&Head, &mut BorderColor)>,
    // What it says, for how long, and how much it was just felt.
    mut now: Local<(Option<Hex>, f32, f32)>,
) {
    let hex = Hex::of(&game);
    let (was, age, felt) = &mut *now;
    if hex != *was {
        (*was, *age, *felt) = (hex, 0.0, 0.0);
    }
    sign.set_if_neq(if hex.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    let Some(hex) = hex else { return };
    let (w, dt) = (&game.world, time.delta_secs());
    // Large while everybody waits for the start, and in nobody's way after that.
    let waits = matches!(w.phase, Phase::Ready(_));
    *age += if waits { 0.0 } else { dt };
    let goes = if w.car.steered.abs() > 0.03 { w.car.steered.signum() } else { 0.0 };
    let feels = match hex {
        Hex::Steering => goes != 0.0,
        Hex::Brakes => controls.raw.brake > 0.2 && w.car.speed > 3.0,
        Hex::Ice => w.car.drift.abs() > 0.12 && w.car.speed > 5.0,
    };
    *felt += (f32::from(feels) - *felt) * (12.0 * dt).min(1.0);
    let calm = (*age / 0.5).min(1.0);
    let size = 1.45 - 0.45 * calm * calm * (3.0 - 2.0 * calm) + 0.08 * *felt;
    let (turn, fill) = &mut *plate;
    // It grows downwards, or it would cover the way to the finish.
    turn.set_if_neq(UiTransform { scale: Vec2::splat(size), translation: Val2::px(0.0, (size - 1.0) * 34.0), ..default() });
    fill.set_if_neq(BackgroundColor(PINK.mix(&PANEL, 0.35 * calm * (1.0 - *felt))));
    for (line, mut text) in &mut lines {
        let says = match (line, hex) {
            (Line::What, _) => hex.name(),
            (_, Hex::Steering) if goes > 0.0 => "You steer left, it goes right",
            (_, Hex::Steering) if goes < 0.0 => "You steer right, it goes left",
            (_, Hex::Steering) => "Left is right, and right is left",
            (_, Hex::Brakes) => "Only the handbrake works",
            (_, Hex::Ice) => "Hardly any grip",
        };
        if text.0 != says {
            text.0 = says.into();
        }
    }
    for mut node in &mut ways {
        let display = if hex == Hex::Steering { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    for (head, mut edge) in &mut heads {
        edge.set_if_neq(BorderColor::all(CREAM.with_alpha(if head.0 == goes { 1.0 } else { 0.35 })));
    }
}
