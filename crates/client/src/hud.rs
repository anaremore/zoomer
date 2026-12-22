//! Speed, score, boost and the course strip.

use bevy::{prelude::*, text::FontSize};
use sim::{
    COMBO_SECONDS, COURSE_LENGTH, HOLE_MAX_SPEED, LIVES, Life, MAX_STYLE_STROKES, Mode, PAR, Phase, SKIP_AFTER,
    STROKE_SECONDS, STYLE_PER_STROKE,
};

use crate::{
    Game, SPACINGS,
    input::{Controls, Device},
    menu::Menu,
    net::{Session, Status},
    scene::Draw,
    settings::Settings,
};

pub const PANEL: Color = Color::srgba(0.14, 0.11, 0.23, 0.92);
pub const CREAM: Color = Color::srgb(0.98, 0.92, 0.81);
pub const ACCENT: Color = Color::srgb(0.96, 0.72, 0.18);
pub const PINK: Color = Color::srgb(1.0, 0.12, 0.55);
pub const DIM: Color = Color::srgb(0.70, 0.64, 0.72);
pub const EMPTY: Color = Color::srgb(0.27, 0.22, 0.38);

#[derive(Component, Clone, Copy, PartialEq)]
enum Label {
    Speed,
    Gear,
    Score,
    Strokes,
    Target,
    Style,
    Combo,
    Ball,
    Message,
    Detail,
    /// The style points paid out at the end, what for, and the total.
    Payout,
    PaidFor,
    Banked,
    Next,
    Help,
}

#[derive(Component, Clone, Copy)]
enum Bar {
    Boost,
    Revs,
    Style,
    Combo,
}

#[derive(Component, Clone, Copy)]
enum Pin {
    Car,
    Ball,
}

/// Holds everything here, so menus can hide it all at once.
#[derive(Component)]
struct Hud;
/// Dark bars at the top and bottom of the introduction.
#[derive(Component)]
struct Letterbox;
/// The message and what goes under it.
#[derive(Component)]
struct Announcement;
/// Everything that is out of the way during the introduction.
#[derive(Component)]
struct Dials;
#[derive(Component)]
struct HelpPanel;
#[derive(Component)]
struct ComboPanel;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (text, bars, panels, visibility).after(Draw));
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

    let hud = commands
        .spawn((Node { width: percent(100), height: percent(100), ..default() }, Hud))
        .id();
    for top in [true, false] {
        let mut node = Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(0),
            ..default()
        };
        if top {
            node.top = px(0);
        } else {
            node.bottom = px(0);
        }
        commands.spawn((ChildOf(hud), Letterbox, node, BackgroundColor(PANEL.with_alpha(1.0))));
    }
    let full = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    };
    let dials = commands.spawn((ChildOf(hud), Dials, full)).id();
    let whole = hud;
    let hud = || ChildOf(dials);
    crate::parts::spawn(&mut commands, dials, medium.clone());

    commands.spawn((
        hud(),
        // Every panel has room for its longest text, so none changes size while driving.
        panel(Node { left: px(28), top: px(24), width: px(350), ..default() }),
        children![
            write(Label::Score, true, 46.0, CREAM),
            write(Label::Strokes, false, 22.0, CREAM),
            write(Label::Target, false, 18.0, DIM),
        ],
    ));
    commands.spawn((
        hud(),
        panel(Node { right: px(28), bottom: px(28), width: px(330), align_items: AlignItems::End, ..default() }),
        children![
            write(Label::Speed, true, 68.0, CREAM),
            write(Label::Gear, true, 26.0, ACCENT),
            bar(Bar::Revs, 288.0, 6.0, CREAM),
            bar(Bar::Boost, 288.0, 14.0, ACCENT),
        ],
    ));
    commands.spawn((
        hud(),
        panel(Node { right: px(28), top: px(24), width: px(280), align_items: AlignItems::End, ..default() }),
        children![
            write(Label::Style, true, 28.0, CREAM),
            bar(Bar::Style, 238.0, 9.0, PINK),
        ],
    ));
    commands.spawn((
        hud(),
        ComboPanel,
        panel(Node { right: px(28), top: px(120), width: px(280), align_items: AlignItems::End, ..default() }),
        children![
            write(Label::Combo, true, 34.0, ACCENT),
            bar(Bar::Combo, 238.0, 6.0, ACCENT),
        ],
    ));

    // The course from tee to hole, with the car and the ball on it.
    commands
        .spawn((
            hud(),
            Node {
                position_type: PositionType::Absolute,
                top: px(30),
                width: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(8),
                ..default()
            },
        ))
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
                Node {
                    width: px(370),
                    padding: UiRect::axes(px(12), px(1)),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(PANEL),
                children![write(Label::Ball, false, 19.0, CREAM)],
            ));
        });

    commands.spawn((
        ChildOf(whole),
        Announcement,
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
            (
                write(Label::Payout, true, 46.0, ACCENT),
                TextShadow { offset: Vec2::splat(3.0), color: Color::srgb(0.14, 0.11, 0.23) },
            ),
            (
                write(Label::PaidFor, false, 22.0, CREAM),
                TextShadow { offset: Vec2::splat(2.0), color: Color::srgb(0.14, 0.11, 0.23) },
            ),
            (
                write(Label::Banked, false, 26.0, ACCENT),
                TextShadow { offset: Vec2::splat(2.0), color: Color::srgb(0.14, 0.11, 0.23) },
            ),
            (
                write(Label::Next, false, 24.0, CREAM),
                TextShadow { offset: Vec2::splat(2.0), color: Color::srgb(0.14, 0.11, 0.23) },
            ),
        ],
    ));
    commands.spawn((
        hud(),
        HelpPanel,
        panel(Node { left: px(28), bottom: px(28), ..default() }),
        children![write(Label::Help, false, 18.0, CREAM)],
    ));
}

fn text(
    game: Res<Game>,
    settings: Res<Settings>,
    session: Res<Session>,
    controls: Res<Controls>,
    boards: Option<Res<crate::boards::Boards>>,
    mut labels: Query<(&Label, &mut Text)>,
) {
    let units = settings.units;
    let w = &game.world;
    let online = session.status == Status::Playing;
    let next = match controls.device {
        _ if online => "Waiting for the others",
        Device::Keyboard if settings.trial.is_some() => "Enter to go back to the shop    R to see it again",
        Device::Gamepad if settings.trial.is_some() => "A to go back to the shop",
        Device::Wheel if settings.trial.is_some() => "Cross to go back to the shop",
        Device::Keyboard if game.is_watching() => "Enter to go back to the leaderboards",
        Device::Gamepad if game.is_watching() => "A to go back to the leaderboards",
        Device::Wheel if game.is_watching() => "Cross to go back to the leaderboards",
        Device::Keyboard => "R to play again    Esc for the menu",
        Device::Gamepad => "A to play again    Menu button for the menu",
        Device::Wheel => "Cross to play again    Options for the menu",
    };
    let race = w.mode == Mode::Race;
    let advice = crate::foot::prompt(&game, &controls).filter(|_| !game.is_watching());
    let whose = game.shows().map(|who| format!("{who}'s round"));
    let whose = whose.or_else(|| Some(format!("Trying {}", crate::shop::find(settings.trial?)?.name)));
    let fate = boards.as_ref().map(|b| b.fate.text()).filter(|t| !t.is_empty() && !online);
    let fate = fate.map_or(String::new(), |t| format!("\n{t}"));
    // Lying in the road, and since when.
    let lying = if let Life::Dying(since) = w.life { Some(w.tick.saturating_sub(since)) } else { None };
    let replay = game.film.is_rolling();
    let skip = match controls.device {
        Device::Keyboard => "Space to skip",
        Device::Gamepad => "A to skip",
        Device::Wheel => "Cross to skip",
    };
    let lives = LIVES.saturating_sub(w.deaths);
    let s = if lives == 1 { "life" } else { "lives" };
    let lives = if lives == 0 { "no lives left".into() } else { format!("{lives} {s} left") };
    let rolling = game.finale.is_some_and(|f| !f.is_over());
    let payout = game.finale.and_then(|f| f.payout()).unwrap_or_default();
    let near_hole = !race && COURSE_LENGTH - w.ball.pos.s < 400.0;
    // A manual gearbox needs the paddles.
    let (boost, lob) =
        if settings.manual { ("R2", "L2") } else { ("right paddle", "left paddle") };
    let prize = crate::legends::prize(&game, &settings);
    for (label, mut text) in &mut labels {
        let new = match label {
            Label::Speed => units.speed(w.foot.map_or(w.car.speed.abs(), |f| f.pace())),
            Label::Gear if w.foot.is_some() => "on foot".into(),
            Label::Gear if w.disabled() => "broken down".into(),
            Label::Gear => {
                let gear = match w.car.gear {
                    ..0 => "reverse".into(),
                    0 => "neutral".into(),
                    g => format!("gear {g}"),
                };
                if settings.manual { gear } else { format!("{gear}   auto") }
            }
            Label::Score => format!("{:.1}", w.score()),
            Label::Strokes if race => {
                let s = if w.near_misses == 1 { "" } else { "es" };
                format!("race   {} near miss{s}", w.near_misses)
            }
            Label::Target if whose.is_some() => whose.clone().unwrap_or_default(),
            Label::Target if online && race => lives.clone(),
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
                let target = w.road.par_time() + PAR as f32 * STROKE_SECONDS;
                let best = game.best.map_or(String::new(), |b| format!("   best {b:.1}"));
                let best = if online { format!("   {lives}") } else { best };
                format!("par {PAR}   target {target:.0}{best}")
            }
            Label::Style => format!("{:.0} style", w.style),
            Label::Combo => format!("x{} {}", w.combo, game.chain.name()),
            Label::Ball => format!(
                "ball {}   hole {}",
                units.distance((w.ball.pos.s - w.car.s).abs()),
                units.distance((COURSE_LENGTH - w.ball.pos.s).max(0.0))
            ),
            Label::Message => match w.phase {
                _ if game.paused => "PAUSED".into(),
                Phase::Ready(_) if game.intro().is_some() => w.road.name().to_uppercase(),
                Phase::Ready(left) => format!("{:.0}", left.ceil()),
                Phase::Done if race => "FINISH!".into(),
                Phase::Done => "IN THE HOLE!".into(),
                Phase::Playing if replay => "REPLAY".into(),
                Phase::Playing if game.message.1 > 0.0 => game.message.0.clone(),
                Phase::Playing if w.is_ghost() => {
                    w.haunting_left().map_or(String::new(), |left| format!("{:.0}", left.ceil()))
                }
                Phase::Playing => String::new(),
            },
            Label::Detail => match w.phase {
                _ if game.paused => "Click the window to keep playing".into(),
                Phase::Ready(_) if game.intro().is_some() => {
                    let length = units.course(COURSE_LENGTH);
                    let what = if race { "Race".into() } else { format!("Golf   par {PAR}") };
                    let skip = match controls.device {
                        _ if online => "",
                        Device::Keyboard => "\nEnter to skip",
                        Device::Gamepad => "\nA to skip",
                        Device::Wheel => "\nCross to skip",
                    };
                    let counts = match game.week {
                        _ if online => "",
                        Some(_) => "\nFor this week's leaderboards",
                        _ => "\nJust for fun, not for the leaderboards",
                    };
                    format!("{what}   {length}   {}{counts}{skip}", w.car.kind.spec().name)
                }
                Phase::Ready(_) if whose.is_some() => whose.clone().unwrap_or_default(),
                Phase::Ready(_) if race => "First to the end of the road".into(),
                Phase::Done if race => format!("{:.1} seconds{prize}{fate}", w.clock),
                Phase::Ready(_) => "Hit the ball down the road".into(),
                Phase::Done => format!(
                    "{:.1}s  +  {} strokes  =  {:.1}{prize}{fate}",
                    w.clock,
                    w.net_strokes(),
                    w.score()
                ),
                Phase::Playing if replay => skip.into(),
                Phase::Playing if lying.is_some_and(|t| t > SKIP_AFTER) => {
                    if online && !w.is_out() { format!("{lives}\n{skip}") } else { skip.into() }
                }
                Phase::Playing if lying.is_some() && online && !w.is_out() => lives.clone(),
                Phase::Playing if lying.is_some() => String::new(),
                Phase::Playing if advice.is_some() => advice.clone().unwrap_or_default(),
                Phase::Playing if near_hole => {
                    format!("Keep the ball under {} at the hole", units.speed(HOLE_MAX_SPEED))
                }
                Phase::Playing if !race && w.car.s > w.ball.pos.s + 12.0 => {
                    "The ball is behind you".into()
                }
                Phase::Playing if w.car.launch > 0.0 && w.car.speed < 1.0 => {
                    format!("LAUNCH {:.0}%", w.car.launch * 100.0)
                }
                Phase::Playing => String::new(),
            },
            Label::Payout => payout[0].clone(),
            Label::PaidFor => payout[1].clone(),
            Label::Banked => payout[2].clone(),
            Label::Next if w.phase == Phase::Done && !rolling => next.into(),
            Label::Next => String::new(),
            Label::Help => format!(
                "{}\nGas and brake: pedals or W S      Steer: wheel or A D\n\
                 Boost: {boost} or Shift      Lob: {lob} or Ctrl\n\
                 Q shift down (stopped: reverse)    E shift up    Tab or circle: camera\n\
                 Handbrake: clutch, square or Space   hold it with the gas for a launch\n\
                 F or cross: horn    G or triangle: police siren\n\
                 C or arrow pad up: get out, get in, steal a car\n\
                 On foot: W A S D and mouse   Shift run   Space jump   hold E repair\n\
                 {}[ ] wheel strength: {:.0}%    P swap pedals{}\n\
                 Look around: drag with the right mouse button, or the wheel's arrow pad\n\
                 Gamepad: triggers, left stick    A handbrake  B boost  X lob  Y camera  LB RB gears  D-pad down: get out\n\
                 {}H show or hide this    Esc menu",
                controls.wheel.device.as_deref().unwrap_or("No wheel found, using the keyboard"),
                if online {
                    String::new()
                } else {
                    format!(
                        "M mode: {}    X car    V course    R restart    N new traffic    T traffic: {}    B bot: {}\n",
                        if race { "race" } else { "golf" },
                        SPACINGS[game.density].1,
                        if game.bot { "on" } else { "off" },
                    )
                },
                settings.wheel_strength * 100.0,
                if settings.swap_pedals { " (swapped)" } else { "" },
                if online {
                    "Enter or T: chat    1 to 6, or left, down and right on a gamepad: say something quick\n\
                     Hold V, the right stick or R3 on the wheel: talk, with voice chat on in the settings\n"
                } else {
                    ""
                },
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
            Bar::Revs => w.car.revs,
            Bar::Style if w.style_strokes() >= MAX_STYLE_STROKES => 1.0,
            Bar::Style => (w.style / STYLE_PER_STROKE).fract(),
            Bar::Combo => w.combo_left / COMBO_SECONDS,
        };
        let width = percent(v.clamp(0.0, 1.0) * 100.0);
        // Any change makes the whole page get laid out again.
        if node.width != width {
            node.width = width;
        }
    }
    for (pin, mut node) in &mut pins {
        let s = match pin {
            Pin::Car => w.car.s,
            // Hidden behind the car's pin in a race.
            Pin::Ball if w.mode == Mode::Race => w.car.s,
            Pin::Ball => w.ball.pos.s,
        };
        let left = percent((s / COURSE_LENGTH).clamp(0.0, 1.0) * 100.0);
        if node.left != left {
            node.left = left;
        }
    }
}

fn visibility(
    menu: Res<Menu>,
    game: Res<Game>,
    mut hud: Single<&mut Visibility, With<Hud>>,
    mut dials: Single<&mut Visibility, (With<Dials>, Without<Hud>)>,
    mut bars: Query<&mut Node, With<Letterbox>>,
    announcement: Single<(&mut Node, &mut BackgroundColor), (With<Announcement>, Without<Letterbox>)>,
) {
    let (mut announcement, mut plate) = announcement.into_inner();
    let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    hud.set_if_neq(show(!menu.open));
    let ending = game.ending();
    dials.set_if_neq(show(game.intro().is_none() && ending.is_none() && !game.film.is_rolling()));
    // Slides away in the last moments, as the camera settles behind the car.
    let share = game.intro().map_or(0.0, |left| (left / 0.6).min(1.0));
    let share = ending.map_or(share, |f| (f.age / 0.3).min(1.0));
    let share = if game.film.is_rolling() { 1.0 } else { share };
    // Lower down, where it doesn't cover the cars, or beside the driver at the end.
    let beside = ending.is_some();
    let place = Node {
        left: percent(if beside { 57.0 } else { 0.0 }),
        width: percent(if beside { 39.0 } else { 100.0 }),
        padding: UiRect::vertical(px(if beside { 14.0 } else { 0.0 })),
        top: percent(match ending {
            Some(_) => 24.0,
            // Out of the middle, where it happens.
            None if game.film.is_rolling() => 71.0,
            None if share > 0.0 => 63.0,
            None => 20.0,
        }),
        ..announcement.clone()
    };
    announcement.set_if_neq(place);
    plate.set_if_neq(BackgroundColor(if beside { PANEL } else { Color::NONE }));
    let height = percent(share * 11.0);
    for mut bar in &mut bars {
        if bar.height != height {
            bar.height = height;
        }
    }
}

fn panels(
    game: Res<Game>,
    keys: Res<ButtonInput<KeyCode>>,
    mut pinned: Local<bool>,
    mut help: Single<&mut Visibility, (With<HelpPanel>, Without<ComboPanel>)>,
    mut combo: Single<&mut Visibility, With<ComboPanel>>,
) {
    if keys.just_pressed(KeyCode::KeyH) && !game.hands_off {
        *pinned = !*pinned;
    }
    let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    // Only when asked for. The settings list every button.
    help.set_if_neq(show(*pinned));
    combo.set_if_neq(show(game.world.combo > 1));
}
