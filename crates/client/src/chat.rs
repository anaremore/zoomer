//! Chat while driving: the last lines fade away at the side, Enter or T opens a
//! line to type in, and one button says something ready-made. In the lobby and
//! at the results the menus show the same lines, see `menu::pages`.

use bevy::{
    input::{ButtonState, InputSystems, keyboard::KeyboardInput},
    prelude::*,
    text::FontSize,
};
use protocol::{MAX_SAY, Say};

use crate::{
    Game,
    audio::UiSound,
    hud::{ACCENT, CREAM, DIM, PANEL},
    input::{Controls, pad},
    menu::Menu,
    net::{Request, Said, Session, Status},
    settings::PLAYER_COLORS,
};

/// Lines on screen at once.
const LINES: usize = 6;
/// Seconds a line stays, and how long it takes to go.
const STAYS: f32 = 9.0;
const FADES: f32 = 1.0;

const PHRASE_KEYS: [KeyCode; 6] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
];
/// The first two phrases are also on a gamepad.
const PHRASE_BUTTONS: [usize; 2] = [pad::LEFT, pad::RIGHT];

#[derive(Resource, Default)]
pub struct Chat {
    /// Not sent yet. Shared with the menus, so nothing is lost when a match starts or ends.
    pub text: String,
    /// Typing while driving. The keyboard then does nothing else.
    pub open: bool,
    /// The keyboard belonged to the chat in this frame.
    pub busy: bool,
    /// The gas key was down when typing began. The car keeps going meanwhile.
    pub gas: bool,
    /// It still is.
    gas_held: Option<KeyCode>,
    buttons: Vec<usize>,
}

/// Adds typed characters, as far as they fit.
pub fn write(text: &mut String, new: &str) {
    for c in new.chars().filter(|c| !c.is_control()) {
        if text.chars().count() < MAX_SAY {
            text.push(c);
        }
    }
}

#[derive(Component)]
struct Column;
#[derive(Component)]
struct Row(usize);
#[derive(Component)]
struct Words(usize);
#[derive(Component)]
struct Draft;
#[derive(Component)]
struct DraftText;

pub fn plugin(app: &mut App) {
    app.init_resource::<Chat>()
        .add_systems(Startup, setup)
        .add_systems(PreUpdate, read.after(InputSystems))
        .add_systems(Update, (show, click).after(crate::scene::Draw));
}

/// Takes the keyboard away from the car while somebody types.
fn read(
    mut typed: MessageReader<KeyboardInput>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    session: Res<Session>,
    menu: Res<Menu>,
    game: Res<Game>,
    controls: Res<Controls>,
    mut chat: ResMut<Chat>,
    mut requests: MessageWriter<Request>,
) {
    let chat = &mut *chat;
    let pressed = |b: &usize| controls.wheel.buttons.contains(b) && !chat.buttons.contains(b);
    let button = PHRASE_BUTTONS.iter().position(pressed);
    chat.buttons.clone_from(&controls.wheel.buttons);
    chat.busy = chat.open;
    if session.status != Status::Playing || menu.open || !session.house.chat {
        chat.open = false;
        typed.clear();
        return;
    }
    let shortcut = keys.any_pressed([
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::AltLeft,
        KeyCode::SuperLeft,
        KeyCode::SuperRight,
    ]);
    if !chat.open {
        let opens = [KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::KeyT];
        // Alt+Enter and the like are not for us.
        let opened = !shortcut && keys.any_just_pressed(opens) && !game.hands_off;
        if !opened {
            typed.clear();
            let key = PHRASE_KEYS.iter().position(|k| keys.just_pressed(*k));
            if let Some(phrase) = key.or(button).filter(|_| !game.hands_off) {
                requests.write(Request::Say(Say::Phrase(phrase as u8)));
            }
            return;
        }
        // Anything typed before the key that opened it was for the car.
        for key in typed.read() {
            if key.state == ButtonState::Pressed && opens.contains(&key.key_code) {
                break;
            }
        }
        chat.gas_held = [KeyCode::KeyW, KeyCode::ArrowUp].into_iter().find(|k| keys.pressed(*k));
        (chat.open, chat.busy, chat.gas) = (true, true, chat.gas_held.is_some());
    }
    for key in typed.read() {
        if key.state == ButtonState::Released {
            chat.gas_held = chat.gas_held.filter(|k| *k != key.key_code);
            continue;
        }
        match key.key_code {
            KeyCode::Escape => chat.open = false,
            KeyCode::Enter | KeyCode::NumpadEnter if !key.repeat => {
                let text = std::mem::take(&mut chat.text);
                if protocol::clean_say(&text).is_some() {
                    requests.write(Request::Say(Say::Text(text)));
                }
                chat.open = false;
            }
            KeyCode::Backspace if shortcut => chat.text.clear(),
            KeyCode::Backspace => drop(chat.text.pop()),
            _ if shortcut => {}
            _ => write(&mut chat.text, key.text.as_deref().unwrap_or("")),
        }
        if !chat.open {
            typed.clear();
            break;
        }
    }
    let control = shortcut && chat.open;
    keys.reset_all();
    if control {
        // Ctrl is only seen going down once.
        keys.press(KeyCode::ControlLeft);
        keys.clear_just_pressed(KeyCode::ControlLeft);
    }
    if !chat.open {
        chat.gas = false;
        if let Some(key) = chat.gas_held.take() {
            keys.press(key);
        }
    }
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    let font = |name: &str, size: f32| TextFont {
        font: assets.load(format!("embedded://zoomer/fonts/{name}.ttf")).into(),
        font_size: FontSize::Px(size),
        ..default()
    };
    let paper = || Node { padding: UiRect::axes(px(12), px(1)), max_width: px(480), ..default() };
    commands
        .spawn((
            Column,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                left: px(28),
                top: px(186),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Start,
                row_gap: px(3),
                ..default()
            },
        ))
        .with_children(|all| {
            for i in 0..LINES {
                all.spawn((
                    Row(i),
                    paper(),
                    BackgroundColor(PANEL),
                    children![(
                        Text::new(""),
                        font("Kanit-BoldItalic", 20.0),
                        TextColor(CREAM),
                        Row(i),
                        children![(
                            Words(i),
                            TextSpan::new(""),
                            font("Kanit-MediumItalic", 20.0),
                            TextColor(CREAM),
                        )],
                    )],
                ));
            }
            all.spawn((
                Draft,
                Node { width: px(480), border: UiRect::left(px(6)), ..paper() },
                BackgroundColor(PANEL.with_alpha(1.0)),
                BorderColor::all(ACCENT),
                children![(DraftText, Text::new(""), font("Kanit-MediumItalic", 22.0), TextColor(CREAM))],
            ));
        });
}

pub fn player_color(index: u8) -> Color {
    let rgb = PLAYER_COLORS[index as usize % PLAYER_COLORS.len()].1;
    Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// How much is left of a line: 1 is all of it.
fn left(line: &Said, open: bool) -> f32 {
    if open { 1.0 } else { ((STAYS + FADES - line.at.elapsed().as_secs_f32()) / FADES).clamp(0.0, 1.0) }
}

fn show(
    chat: Res<Chat>,
    session: Res<Session>,
    menu: Res<Menu>,
    time: Res<Time<Real>>,
    mut column: Single<&mut Visibility, With<Column>>,
    mut rows: Query<(&Row, &mut Node, &mut BackgroundColor), (Without<Text>, Without<Draft>)>,
    mut names: Query<(&Row, &mut Text, &mut TextColor), Without<DraftText>>,
    mut words: Query<(&Words, &mut TextSpan, &mut TextColor), Without<Text>>,
    mut draft: Single<&mut Node, With<Draft>>,
    mut draft_text: Single<(&mut Text, &mut TextColor), (With<DraftText>, Without<Row>)>,
) {
    let on = session.status == Status::Playing && !menu.open;
    column.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    if !on {
        return;
    }
    let first = session.chat.len().saturating_sub(LINES);
    let line = |i: usize| session.chat.get(first + i).map(|l| (l, left(l, chat.open)));
    for (row, mut node, mut paper) in &mut rows {
        let share = line(row.0).map_or(0.0, |l| l.1);
        let display = if share > 0.0 { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        paper.set_if_neq(BackgroundColor(PANEL.with_alpha(0.8 * share)));
    }
    for (row, mut text, mut color) in &mut names {
        let Some((l, share)) = line(row.0) else { continue };
        if text.0 != l.name {
            text.0.clone_from(&l.name);
        }
        color.set_if_neq(TextColor(player_color(l.color).with_alpha(share)));
    }
    for (row, mut text, mut color) in &mut words {
        let Some((l, share)) = line(row.0) else { continue };
        let new = format!("  {}", l.text);
        if text.0 != new {
            text.0 = new;
        }
        color.set_if_neq(TextColor(CREAM.with_alpha(share)));
    }
    let display = if chat.open { Display::Flex } else { Display::None };
    if draft.display != display {
        draft.display = display;
    }
    let (new, color) = if chat.text.is_empty() {
        ("Enter to send, Esc to close".into(), DIM)
    } else {
        let caret = if time.elapsed_secs().fract() < 0.6 { "|" } else { "" };
        (format!("{}{caret}", chat.text), CREAM)
    };
    if draft_text.0.0 != new {
        draft_text.0.0 = new;
        draft_text.1.0 = color;
    }
}

/// A little sound when somebody else says something.
fn click(session: Res<Session>, mut sounds: MessageWriter<UiSound>, mut heard: Local<Option<u32>>) {
    let last = session.chat.last();
    let number = last.map(|l| l.number);
    if number != *heard {
        // Not for what was said before we came.
        let fresh = heard.is_some() || session.chat.len() == 1;
        *heard = number;
        let you = session.room.as_ref().map(|r| r.you);
        if fresh && last.is_some_and(|l| Some(l.from) != you) {
            sounds.write(UiSound::Move);
        }
    }
}
