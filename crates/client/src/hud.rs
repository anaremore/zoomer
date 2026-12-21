//! Speed, score, boost and the course strip.

use bevy::{prelude::*, text::FontSize};
use sim::{
    COMBO_SECONDS, COURSE_LENGTH, HOLE_MAX_SPEED, MAX_STYLE_STROKES, Mode, PAR, PAR_TIME, Phase,
    STROKE_SECONDS, STYLE_PER_STROKE,
};

use crate::{Game, SPACINGS, input::Controls, scene::Draw, settings::Settings};

const PANEL: Color = Color::srgba(0.14, 0.11, 0.23, 0.92);
const CREAM: Color = Color::srgb(0.98, 0.92, 0.81);
const ACCENT: Color = Color::srgb(0.96, 0.72, 0.18);
const PINK: Color = Color::srgb(1.0, 0.12, 0.55);
const DIM: Color = Color::srgb(0.70, 0.64, 0.72);
const EMPTY: Color = Color::srgb(0.27, 0.22, 0.38);

#[derive(Component, Clone, Copy, PartialEq)]
enum Label {
    Speed,
    Score,
    Strokes,
    Target,
    Style,
    Combo,
    Ball,
    Message,
    Detail,
    Help,
}

#[derive(Component, Clone, Copy)]
enum Bar {
    Boost,
    Style,
    Combo,
}

#[derive(Component, Clone, Copy)]
enum Pin {
    Car,
    Ball,
}

#[derive(Component)]
struct HelpPanel;
#[derive(Component)]
struct ComboPanel;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (text, bars, panels).after(Draw));
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    let bold: Handle<Font> = assets.load("embedded://zoomer/fonts/Kanit-BoldItalic.ttf");
    let medium: Handle<Font> = assets.load("embedded://zoomer/fonts/Kanit-MediumItalic.ttf");
    let write = |label: Label, heavy: bool, size: f32, color: Color| {
        (
            Text::new(""),
            TextFont {
                font: if heavy { bold.clone() } else { medium.clone() }.into(),
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
            label,
        )
    };
    let panel = |node: Node| {
        (
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(px(18), px(8)),
                border: UiRect::left(px(6)),
                ..node
            },
            BackgroundColor(PANEL),
            BorderColor::all(ACCENT),
        )
    };
    let bar = |kind: Bar, width: f32, height: f32, color: Color| {
        (
            Node { width: px(width), height: px(height), margin: UiRect::vertical(px(5)), ..default() },
            BackgroundColor(EMPTY),
            children![(
                Node { height: percent(100), width: percent(0), ..default() },
                BackgroundColor(color),
                kind,
            )],
        )
    };

    commands.spawn((
        panel(Node { left: px(28), top: px(24), ..default() }),
        children![
            write(Label::Score, true, 46.0, CREAM),
            write(Label::Strokes, false, 22.0, CREAM),
            write(Label::Target, false, 18.0, DIM),
        ],
    ));
    commands.spawn((
        panel(Node { right: px(28), bottom: px(28), align_items: AlignItems::End, ..default() }),
        children![
            write(Label::Speed, true, 68.0, CREAM),
            bar(Bar::Boost, 230.0, 14.0, ACCENT),
        ],
    ));
    commands.spawn((
        panel(Node { right: px(28), top: px(24), align_items: AlignItems::End, ..default() }),
        children![
            write(Label::Style, true, 28.0, CREAM),
            bar(Bar::Style, 190.0, 9.0, PINK),
        ],
    ));
    commands.spawn((
        ComboPanel,
        panel(Node { right: px(28), top: px(120), align_items: AlignItems::End, ..default() }),
        children![
            write(Label::Combo, true, 34.0, ACCENT),
            bar(Bar::Combo, 150.0, 6.0, ACCENT),
        ],
    ));

    // The course from tee to hole, with the car and the ball on it.
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            top: px(30),
            width: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(8),
            ..default()
        })
        .with_children(|top| {
            top.spawn((Node { width: percent(40), height: px(8), ..default() }, BackgroundColor(PANEL)))
                .with_children(|strip| {
                    for (pin, color, size) in [(Pin::Car, CREAM, 18.0), (Pin::Ball, PINK, 22.0)] {
                        strip.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                width: px(size),
                                height: px(size),
                                top: px(4.0 - size / 2.0),
                                margin: UiRect::left(px(-size / 2.0)),
                                border: UiRect::all(px(3)),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(color),
                            BorderColor::all(PANEL),
                            pin,
                        ));
                    }
                    strip.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            right: px(-4),
                            top: px(-10),
                            width: px(8),
                            height: px(28),
                            ..default()
                        },
                        BackgroundColor(ACCENT),
                    ));
                });
            top.spawn((
                Node { padding: UiRect::axes(px(12), px(1)), ..default() },
                BackgroundColor(PANEL),
                children![write(Label::Ball, false, 19.0, CREAM)],
            ));
        });

    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            top: percent(20),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            ..default()
        },
        children![
            (
                write(Label::Message, true, 74.0, CREAM),
                TextLayout::justify(Justify::Center),
                TextShadow { offset: Vec2::splat(4.0), color: Color::srgb(0.14, 0.11, 0.23) },
            ),
            (
                write(Label::Detail, false, 30.0, CREAM),
                TextLayout::justify(Justify::Center),
                TextShadow { offset: Vec2::splat(2.5), color: Color::srgb(0.14, 0.11, 0.23) },
            ),
        ],
    ));
    commands.spawn((
        HelpPanel,
        panel(Node { left: px(28), bottom: px(28), ..default() }),
        children![write(Label::Help, false, 18.0, CREAM)],
    ));
}

fn text(
    game: Res<Game>,
    controls: Res<Controls>,
    settings: Res<Settings>,
    mut labels: Query<(&Label, &mut Text)>,
) {
    let units = settings.units;
    let w = &game.world;
    let race = w.mode == Mode::Race;
    let near_hole = !race && COURSE_LENGTH - w.ball.pos.s < 400.0;
    for (label, mut text) in &mut labels {
        let new = match label {
            Label::Speed => units.speed(w.car.speed),
            Label::Score => format!("{:.1}", w.score()),
            Label::Strokes if race => {
                let s = if w.near_misses == 1 { "" } else { "es" };
                format!("race   {} near miss{s}", w.near_misses)
            }
            Label::Target if race => game.best.map_or(String::new(), |b| format!("best {b:.1}")),
            Label::Ball if race => {
                format!("finish {}", units.distance((COURSE_LENGTH - w.car.s).max(0.0)))
            }
            Label::Strokes => {
                let off = w.style_strokes().min(w.strokes);
                let style = if off > 0 { format!("  -{off} style") } else { String::new() };
                let s = if w.strokes == 1 { "" } else { "s" };
                format!("{} stroke{s}{style}   {:.1}s", w.strokes, w.clock)
            }
            Label::Target => {
                let target = PAR_TIME + PAR as f32 * STROKE_SECONDS;
                let best = game.best.map_or(String::new(), |b| format!("   best {b:.1}"));
                format!("par {PAR}   target {target:.0}{best}")
            }
            Label::Style => format!("{:.0} style", w.style),
            Label::Combo => format!("x{} near miss", w.combo),
            Label::Ball => format!(
                "ball {}   hole {}",
                units.distance((w.ball.pos.s - w.car.s).max(0.0)),
                units.distance((COURSE_LENGTH - w.ball.pos.s).max(0.0))
            ),
            Label::Message => match w.phase {
                _ if game.paused => "PAUSED".into(),
                Phase::Ready(left) => format!("{:.0}", left.ceil()),
                Phase::Done if race => "FINISH!".into(),
                Phase::Done => "IN THE HOLE!".into(),
                Phase::Playing if game.message.1 > 0.0 => game.message.0.clone(),
                Phase::Playing => String::new(),
            },
            Label::Detail => match w.phase {
                _ if game.paused => "Click the window to keep playing".into(),
                Phase::Ready(_) if race => "First to the end of the road".into(),
                Phase::Done if race => format!("{:.1} seconds\nR to race again", w.clock),
                Phase::Ready(_) => "Hit the ball down the road".into(),
                Phase::Done => format!(
                    "{:.1}s  +  {} strokes  =  {:.1}\nR to play again",
                    w.clock,
                    w.net_strokes(),
                    w.score()
                ),
                Phase::Playing if near_hole => {
                    format!("Keep the ball under {} at the hole", units.speed(HOLE_MAX_SPEED))
                }
                Phase::Playing => String::new(),
            },
            Label::Help => format!(
                "{}\nGas and brake: pedals or W S      Steer: wheel or A D\n\
                 Boost: right paddle or Space      Lob: left paddle or Shift\n\
                 M mode: {}    C car    F horn    G siren    R restart    N new traffic    T traffic: {}    B bot: {}\n\
                 E effects: {}    [ ] wheel strength: {:.0}%    P swap pedals{}\n\
                 H show or hide this    Esc quit",
                controls.wheel.device.as_deref().unwrap_or("No wheel found, using the keyboard"),
                if race { "race" } else { "golf" },
                SPACINGS[game.density].1,
                if game.bot { "on" } else { "off" },
                game.effects.name(),
                controls.strength * 100.0,
                if controls.swap_pedals { " (swapped)" } else { "" },
            ),
        };
        if text.0 != new {
            text.0 = new;
        }
    }
}

fn bars(
    game: Res<Game>,
    mut bars: Query<(&Bar, &mut Node), Without<Pin>>,
    mut pins: Query<(&Pin, &mut Node), Without<Bar>>,
) {
    let w = &game.world;
    for (bar, mut node) in &mut bars {
        let v = match bar {
            Bar::Boost => w.boost,
            Bar::Style if w.style_strokes() >= MAX_STYLE_STROKES => 1.0,
            Bar::Style => (w.style / STYLE_PER_STROKE).fract(),
            Bar::Combo => w.combo_left / COMBO_SECONDS,
        };
        node.width = percent(v.clamp(0.0, 1.0) * 100.0);
    }
    for (pin, mut node) in &mut pins {
        let s = match pin {
            Pin::Car => w.car.s,
            // Hidden behind the car's pin in a race.
            Pin::Ball if w.mode == Mode::Race => w.car.s,
            Pin::Ball => w.ball.pos.s,
        };
        node.left = percent((s / COURSE_LENGTH).clamp(0.0, 1.0) * 100.0);
    }
}

fn panels(
    game: Res<Game>,
    keys: Res<ButtonInput<KeyCode>>,
    mut pinned: Local<bool>,
    mut help: Single<&mut Visibility, (With<HelpPanel>, Without<ComboPanel>)>,
    mut combo: Single<&mut Visibility, With<ComboPanel>>,
) {
    if keys.just_pressed(KeyCode::KeyH) {
        *pinned = !*pinned;
    }
    let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    // Help is up before play and when it is asked for, and out of the way otherwise.
    let idle = game.paused || game.world.phase != Phase::Playing;
    help.set_if_neq(show(*pinned || idle));
    combo.set_if_neq(show(game.world.combo > 1));
}
