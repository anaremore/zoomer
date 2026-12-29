//! Chat while driving: the last lines fade away at the side, Enter or T opens a
//! line to type in, and one button says something ready-made. In the lobby and
//! at the results the menus show the same lines, see `menu::pages`.

use std::time::Instant;

use bevy::{
    input::{ButtonState, InputSystems, keyboard::KeyboardInput, mouse::{MouseScrollUnit, MouseWheel}},
    prelude::*,
    text::FontSize,
};
use protocol::{MAX_SAY, Say};

use crate::{
    Game,
    audio::UiSound,
    binds::{Action, Press},
    hud::{ACCENT, CREAM, DIM, PANEL},
    input::{Controls, Device},
    menu::Menu,
    net::{Request, Said, Session, Status},
    prompts::{Marked, Style, key},
    settings::{PLAYER_COLORS, Settings},
};

/// Lines on screen at once.
const LINES: usize = 6;
/// Seconds a line stays, and how long it takes to go.
const STAYS: f32 = 9.0;
const FADES: f32 = 1.0;
/// Older lines on the road stay this long after the last turn of the mouse wheel.
const READS: f32 = 6.0;
/// At least as many as fit in the box on the pages.
const FEWEST: usize = 3;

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
    /// Somebody reads older lines: when the last one of those came that they see.
    read_to: Option<Instant>,
    /// Seconds until the road shows the newest ones again.
    reads: f32,
}

impl Chat {
    /// How many of the lines there are down to the last one that shows.
    pub fn end(&self, lines: &[Said]) -> usize {
        self.read_to.map_or(lines.len(), |at| lines.partition_point(|l| l.at <= at))
    }

    /// Whoever says something wants to see it.
    pub fn newest(&mut self) {
        self.read_to = None;
    }

    /// Goes back in what was said, or forward again. `fit` lines show at once.
    fn turn(&mut self, by: isize, lines: &[Said], fit: usize) {
        let end = self.end(lines).saturating_add_signed(by).clamp(fit.min(lines.len()), lines.len());
        self.read_to = (end < lines.len()).then(|| lines[end - 1].at);
    }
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
/// Says that there is more below.
#[derive(Component)]
struct Newest;

pub fn plugin(app: &mut App) {
    app.init_resource::<Chat>()
        .add_systems(Startup, setup)
        .add_systems(PreUpdate, read.after(InputSystems))
        .add_systems(Update, (turn, show, click).chain().after(crate::scene::Draw).in_set(crate::clips::Told));
}

/// The keys that the player chose for something.
fn keys_for(settings: &Settings, action: Action) -> impl Iterator<Item = KeyCode> {
    settings.bound(Device::Keyboard, action).into_iter().flatten().filter_map(|p| if let Press::Key(k) = p { Some(k) } else { None })
}

/// Takes the keyboard away from the car while somebody types.
fn read(
    mut typed: MessageReader<KeyboardInput>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    session: Res<Session>,
    menu: Res<Menu>,
    (game, playing, dj): (Res<Game>, Res<crate::lot::casino::table::Playing>, Res<crate::lot::dj::Dj>),
    controls: Res<Controls>,
    settings: Res<Settings>,
    mut chat: ResMut<Chat>,
    mut requests: MessageWriter<Request>,
) {
    let chat = &mut *chat;
    chat.busy = chat.open;
    if session.status != Status::Playing || menu.open || !session.house.chat {
        // The gas too, or the car would drive on by itself in the next round.
        (chat.open, chat.gas, chat.gas_held) = (false, false, None);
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
        // Where there are buttons, Enter is for them, and in Cut Up already as they come.
        let buttons = menu.chooses || dj.open || crate::highway::is_told(&game) && crate::highway::may_go_again(&game, &session);
        let mut opens = if buttons { vec![] } else { vec![KeyCode::Enter, KeyCode::NumpadEnter] };
        opens.extend(keys_for(&settings, Action::Chat));
        // Alt+Enter and the like are not for us.
        let opened = !shortcut && keys.any_just_pressed(opens.iter().copied()) && !game.hands_off;
        if !opened {
            typed.clear();
            let phrase = (0..6).find(|i| controls.newly(Action::Phrase(*i)));
            // The same buttons choose at the table and in the list of the DJ, and those of a gamepad on a card.
            let chooses = playing.sits() || dj.open || menu.chooses && controls.device != Device::Keyboard;
            if let Some(phrase) = phrase.filter(|_| !game.hands_off && !chooses) {
                requests.write(Request::Say(Say::Phrase(phrase)));
            }
            return;
        }
        // Anything typed before the key that opened it was for the car.
        for key in typed.read() {
            if key.state == ButtonState::Pressed && opens.contains(&key.key_code) {
                break;
            }
        }
        chat.gas_held = keys_for(&settings, Action::Gas).find(|k| keys.pressed(*k));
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
                chat.newest();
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
                Newest,
                Node { display: Display::None, margin: UiRect::left(px(12)), ..default() },
                Marked::new("", Style { size: 18.0, heavy: false, color: ACCENT, shadow: 2.0, center: false, wrap: false }),
            ));
            all.spawn((
                Draft,
                Node { width: px(480), border: UiRect::left(px(6)), ..paper() },
                BackgroundColor(PANEL.with_alpha(1.0)),
                BorderColor::all(ACCENT),
                children![(DraftText, Marked::new("", Style { size: 22.0, heavy: false, color: CREAM, shadow: 0.0, center: false, wrap: true }))],
            ));
        });
}

/// The mouse wheel goes back in what was said, on the road and on the pages. So do Page Up and Page Down where nothing else
/// has the keyboard, and on the pages the right stick of a gamepad.
fn turn(
    mut wheeled: MessageReader<MouseWheel>,
    mut typed: MessageReader<KeyboardInput>,
    session: Res<Session>,
    (menu, screen): (Res<Menu>, Res<State<crate::Screen>>),
    (controls, game): (Res<Controls>, Res<Game>),
    time: Res<Time<Real>>,
    mut chat: ResMut<Chat>,
    mut rest: Local<f32>,
    mut before: Local<Status>,
) {
    let dt = time.delta_secs().min(0.05);
    let road = session.status == Status::Playing && !menu.open;
    let page = !road && menu.shows_chat(*screen.get(), session.status);
    if std::mem::replace(&mut *before, session.status) != session.status || !session.house.chat || !(road || page) {
        (chat.read_to, *rest) = (None, 0.0);
        wheeled.clear();
        typed.clear();
        return;
    }
    // At a meet it moves the camera, unless they are writing.
    if road && game.world.is_meet() && !chat.open {
        wheeled.clear();
    }
    // Upwards is back. A touchpad counts in pixels.
    for w in wheeled.read() {
        *rest -= if w.unit == MouseScrollUnit::Line { w.y } else { w.y / 30.0 };
    }
    if page {
        *rest += (controls.pad.right[1].abs() - 0.3).max(0.0) * controls.pad.right[1].signum() * 18.0 * dt;
    }
    for key in typed.read().filter(|k| k.state == ButtonState::Pressed && (page || chat.open)) {
        *rest += match key.key_code {
            KeyCode::PageUp => -3.0,
            KeyCode::PageDown => 3.0,
            _ => 0.0,
        };
    }
    let by = rest.trunc();
    *rest -= by;
    if by != 0.0 {
        chat.turn(by as isize, &session.chat, if road { LINES } else { FEWEST });
        chat.reads = READS;
    } else if road && chat.read_to.is_some() && !chat.open {
        chat.reads -= dt;
        if chat.reads <= 0.0 {
            chat.read_to = None;
        }
    }
}

pub fn player_color(index: u8) -> Color {
    let rgb = PLAYER_COLORS[index as usize % PLAYER_COLORS.len()].1;
    Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// How much is left of a line: 1 is all of it.
fn left(line: &Said, open: bool, now: Instant) -> f32 {
    if open { 1.0 } else { ((STAYS + FADES - now.saturating_duration_since(line.at).as_secs_f32()) / FADES).clamp(0.0, 1.0) }
}

/// What it says under older lines.
pub fn newer(count: usize) -> String {
    if count == 0 { String::new() } else { format!("{count} newer") }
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
    mut draft_text: Single<&mut Marked, (With<DraftText>, Without<Newest>)>,
    mut newest: Single<(&mut Marked, &mut Node), (With<Newest>, Without<Draft>, Without<Row>)>,
) {
    let on = session.status == Status::Playing && !menu.open;
    column.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    if !on {
        return;
    }
    let end = chat.end(&session.chat);
    let first = end.saturating_sub(LINES);
    let now = time.last_update().unwrap_or_else(Instant::now);
    let line = |i: usize| session.chat[..end].get(first + i).map(|l| (l, left(l, chat.open || chat.read_to.is_some(), now)));
    let missed = newer(session.chat.len() - end);
    if newest.0.text != missed {
        newest.1.display = if missed.is_empty() { Display::None } else { Display::Flex };
        newest.0.text = missed;
    }
    for (row, mut node, mut paper) in &mut rows {
        let share = line(row.0).map_or(0.0, |l| l.1);
        let display = if share > 0.0 { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        paper.set_if_neq(BackgroundColor(PANEL.with_alpha(PANEL.alpha() * share)));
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
        (format!("{} to send, {} to close", key("Enter"), key("Esc")), DIM)
    } else {
        let caret = if time.elapsed_secs().fract() < 0.6 { "|" } else { "" };
        (format!("{}{caret}", chat.text), CREAM)
    };
    if draft_text.text != new {
        draft_text.text = new;
        draft_text.style.color = color;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_lines_stay_in_view_while_others_talk() {
        let start = Instant::now();
        let line = |i: u64| Said { number: 0, from: 1, name: "Ann".into(), color: 0, text: i.to_string(), phrase: false, at: start + std::time::Duration::from_millis(i) };
        let mut lines: Vec<Said> = (0..10).map(line).collect();
        let mut chat = Chat::default();
        chat.turn(-3, &lines, LINES);
        assert_eq!(chat.end(&lines), 7);
        lines.push(line(10));
        lines.remove(0);
        assert_eq!(lines[chat.end(&lines) - 1].text, "6");
        chat.turn(-50, &lines, LINES);
        assert_eq!(chat.end(&lines), LINES);
        chat.turn(50, &lines, LINES);
        lines.push(line(11));
        assert_eq!(chat.end(&lines), lines.len(), "and then the newest ones again");
    }

    /// Whoever types with the gas down drives on meanwhile, but not into the next round.
    #[test]
    fn the_gas_is_off_once_the_match_or_a_menu_ends_the_typing() {
        let mut app = App::new();
        app.insert_resource(Game::new(default(), default(), false))
            .insert_resource(Menu::for_tests())
            .insert_resource(Controls::new(false))
            .init_resource::<Settings>()
            .init_resource::<Session>()
            .init_resource::<crate::lot::casino::table::Playing>()
            .init_resource::<crate::lot::dj::Dj>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Chat>()
            .add_message::<KeyboardInput>()
            .add_message::<Request>()
            .add_systems(Update, read);
        app.world_mut().resource_mut::<Session>().house.chat = true;
        app.world_mut().resource_mut::<Game>().hands_off = false;
        for menu in [false, true] {
            app.world_mut().resource_mut::<Session>().status = Status::Playing;
            app.world_mut().resource_mut::<Menu>().open = false;
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.press(KeyCode::KeyW);
            keys.press(KeyCode::Enter);
            app.update();
            let chat = app.world().resource::<Chat>();
            assert!(chat.open && chat.gas);
            if menu {
                app.world_mut().resource_mut::<Menu>().open = true;
            } else {
                app.world_mut().resource_mut::<Session>().status = Status::Results;
            }
            app.update();
            let chat = app.world().resource::<Chat>();
            assert!(!chat.open && !chat.gas && chat.gas_held.is_none(), "{menu}");
        }
    }
}
