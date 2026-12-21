//! Step 1: prove that the wheel, SDL3 force feedback and Bevy work together.
//!
//! `--probe` checks the wheel without a window and never applies any force.
//! `--screenshot <file>` saves a picture of the window and exits.

use std::time::Duration;

use bevy::{
    app::AppExit,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    text::FontSize,
    window::PrimaryWindow,
};
use wheel::{Command, Effect, Telemetry, Wheel, limiter::MAX_FORCE};

const START_STRENGTH: f32 = 0.10;
const STRENGTH_STEP: f32 = 0.05;
const BARS: usize = 6;

#[derive(Resource)]
struct WheelLink(Wheel);

#[derive(Resource)]
struct Test {
    strength: f32,
    invert: bool,
    toggled: Effect,
    /// Set once a push has moved the wheel the right way.
    direction: Direction,
    push_start: Option<(f32, f32)>,
}

#[derive(PartialEq, Clone, Copy)]
enum Direction {
    Unknown,
    Correct,
    Backwards,
}

#[derive(Resource)]
struct ScreenshotPath(Option<String>);

#[derive(Component)]
struct Status;
#[derive(Component)]
struct BarFill(usize);
#[derive(Component)]
struct BarLabel(usize);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--probe") {
        return probe();
    }
    let screenshot = args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1).cloned());

    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Zoomer wheel test".into(),
                        resolution: (1000, 760).into(),
                        ..default()
                    }),
                    ..default()
                })
                // SDL must be the only library that opens the wheel.
                .disable::<bevy::gilrs::GilrsPlugin>(),
        )
        .insert_resource(ClearColor(Color::srgb(0.13, 0.12, 0.2)))
        .insert_resource(WheelLink(Wheel::start()))
        .insert_resource(ScreenshotPath(screenshot))
        .insert_resource(Test {
            strength: START_STRENGTH,
            invert: true,
            toggled: Effect::Off,
            direction: Direction::Unknown,
            push_start: None,
        })
        .add_systems(Startup, setup)
        .add_systems(Update, (control, display).chain())
        .add_systems(Update, take_screenshot)
        .run();
}

fn probe() {
    let wheel = Wheel::start();
    for _ in 0..30 {
        wheel.send(Command::default());
        std::thread::sleep(Duration::from_millis(100));
    }
    println!("{:#?}", wheel.telemetry());
}

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands
        .spawn(Node {
            width: percent(100),
            height: percent(100),
            padding: UiRect::all(px(28)),
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
            ..default()
        })
        .with_children(|root| {
            for i in 0..BARS {
                root.spawn(Node { align_items: AlignItems::Center, ..default() })
                    .with_children(|row| {
                        row.spawn((
                            Node { width: px(260), ..default() },
                            Text::new(""),
                            TextFont { font_size: FontSize::Px(18.0), ..default() },
                            BarLabel(i),
                        ));
                        row.spawn((
                            Node { width: px(660), height: px(20), ..default() },
                            BackgroundColor(Color::srgb(0.22, 0.2, 0.32)),
                        ))
                        .with_child((
                            Node {
                                position_type: PositionType::Absolute,
                                height: percent(100),
                                ..default()
                            },
                            BackgroundColor(if i == 0 {
                                Color::srgb(0.95, 0.45, 0.35)
                            } else {
                                Color::srgb(0.95, 0.75, 0.25)
                            }),
                            BarFill(i),
                        ));
                    });
            }
            root.spawn((
                Node { margin: UiRect::top(px(12)), ..default() },
                Text::new(""),
                TextFont { font_size: FontSize::Px(19.0), ..default() },
                Status,
            ));
        });
}

fn control(
    keys: Res<ButtonInput<KeyCode>>,
    window: Query<&Window, With<PrimaryWindow>>,
    link: Res<WheelLink>,
    mut test: ResMut<Test>,
    mut exit: MessageWriter<AppExit>,
) {
    let telemetry = link.0.telemetry();
    let focused = window.single().is_ok_and(|w| w.focused);
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        test.strength = (test.strength + STRENGTH_STEP).min(MAX_FORCE);
    }
    if keys.just_pressed(KeyCode::ArrowDown) {
        test.strength = (test.strength - STRENGTH_STEP).max(STRENGTH_STEP);
    }
    if keys.just_pressed(KeyCode::KeyI) {
        test.invert = !test.invert;
        test.direction = Direction::Unknown;
        test.toggled = Effect::Off;
    }
    // A centering force in the wrong direction would drive the wheel to its stop.
    if keys.just_pressed(KeyCode::KeyC) && test.direction == Direction::Correct {
        test.toggled = toggle(test.toggled, Effect::Center);
    }
    if keys.just_pressed(KeyCode::KeyV) {
        test.toggled = toggle(test.toggled, Effect::Texture);
    }
    if keys.just_pressed(KeyCode::Space) || !focused || telemetry.device.is_none() {
        test.toggled = Effect::Off;
    }

    let push = f32::from(keys.pressed(KeyCode::ArrowRight))
        - f32::from(keys.pressed(KeyCode::ArrowLeft));
    let pushing = focused && push != 0.0 && !keys.pressed(KeyCode::Space);
    if pushing {
        match test.push_start {
            Some((dir, from)) if dir == push => {
                let moved = (telemetry.steering_deg - from) * push;
                if moved > 8.0 {
                    test.direction = Direction::Correct;
                } else if moved < -8.0 {
                    test.direction = Direction::Backwards;
                    test.toggled = Effect::Off;
                }
            }
            _ => test.push_start = Some((push, telemetry.steering_deg)),
        }
    } else {
        test.push_start = None;
    }

    link.0.send(Command {
        effect: match () {
            _ if !focused => Effect::Off,
            _ if pushing => Effect::Push(push),
            _ => test.toggled,
        },
        strength: test.strength,
        invert: test.invert,
        ..default()
    });
}

fn toggle(current: Effect, wanted: Effect) -> Effect {
    if current == wanted { Effect::Off } else { wanted }
}

fn display(
    link: Res<WheelLink>,
    test: Res<Test>,
    mut status: Single<&mut Text, (With<Status>, Without<BarLabel>)>,
    mut fills: Query<(&BarFill, &mut Node)>,
    mut labels: Query<(&BarLabel, &mut Text), Without<Status>>,
) {
    let t = link.0.telemetry();
    // Bar 0 is force, bar 1 is steering, and the rest are the pedals.
    let value = |i: usize| match i {
        0 => t.force / MAX_FORCE,
        _ => t.axes.get(i - 1).copied().unwrap_or(0.0),
    };
    for (bar, mut node) in &mut fills {
        let v = value(bar.0).clamp(-1.0, 1.0);
        if bar.0 < 2 {
            node.left = percent(50.0 + v.min(0.0) * 50.0);
            node.width = percent(v.abs() * 50.0);
        } else {
            node.left = percent(0);
            node.width = percent((v + 1.0) * 50.0);
        }
    }
    for (bar, mut text) in &mut labels {
        text.0 = match bar.0 {
            0 => format!("Force {:+.0}%", t.force * 100.0),
            1 => format!("Steering {:+.0} deg", t.steering_deg),
            i if i <= t.axes.len() => format!("Axis {} {:+.2}", i - 1, value(i)),
            _ => "-".into(),
        };
    }
    status.0 = status_text(&t, &test);
}

fn status_text(t: &Telemetry, test: &Test) -> String {
    let device = match (&t.device, t.force_feedback) {
        (Some(name), true) => format!("{name}: force feedback ready"),
        (Some(name), false) => format!("{name}: NO FORCE FEEDBACK"),
        (None, _) => "Looking for a wheel...".into(),
    };
    let direction = match test.direction {
        Direction::Unknown => "not checked yet: hold Left or Right",
        Direction::Correct => "correct",
        Direction::Backwards => "BACKWARDS: press I to fix, then try again",
    };
    let center = if test.direction == Direction::Correct {
        ""
    } else {
        "  (locked until the direction is correct)"
    };
    format!(
        "{device}\n{}\n\
         Strength {:.0}% (limit {:.0}%)    Flipped: {}\n\
         Force direction: {direction}\n\
         Buttons {:?}\n\
         Loop {:.0} Hz    Force updates {}/s, {:.2} ms average, {:.2} ms worst\n\n\
         KEEP BOTH HANDS CLEAR OF THE SPOKES AND HOLD THE RIM LIGHTLY\n\n\
         Hold Left / Right   push the wheel\n\
         Up / Down           change strength\n\
         I                   flip force direction\n\
         C                   centering on/off{center}\n\
         V                   vibration on/off\n\
         Space               stop all force\n\
         Esc                 quit",
        t.error.as_deref().unwrap_or(""),
        test.strength * 100.0,
        MAX_FORCE * 100.0,
        if test.invert { "yes" } else { "no" },
        t.buttons,
        t.loop_hz,
        t.updates_per_sec,
        t.update_ms_avg,
        t.update_ms_max,
    )
}

fn take_screenshot(
    mut commands: Commands,
    path: Res<ScreenshotPath>,
    time: Res<Time<Real>>,
    mut taken: Local<bool>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = &path.0 else { return };
    let now = time.elapsed_secs();
    if now > 5.0 && !*taken {
        *taken = true;
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
    }
    if now > 7.0 {
        exit.write(AppExit::Success);
    }
}
