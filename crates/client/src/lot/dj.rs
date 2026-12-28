//! Asking DJ Mulligan for a song: the list one gets at his stage, what is on it, and the note when another song begins.
//! `protocol::dj` has the songs and the rules. With others the server keeps the line, and alone this does.

use std::time::{Duration, Instant};

use bevy::{prelude::*, window::PrimaryWindow};
use protocol::{NOBODY, dj::{SONGS, Show, Wish}};
use sim::{Act, Phase, Road, TICK_RATE, meet};

use crate::{
    Game,
    art::scatter,
    audio::{Cue, Ears, UiSound},
    binds::{Action, Labels, Names},
    clips::Told,
    hud::{ACCENT, CREAM, DIM, PANEL},
    input::{Controls, Device, pad},
    menu::{INK, Menu, ui::{El, Fonts, Spot, bold, column, dot, line, medium, spring}},
    net::{Request, Session},
    people::barks::{Barks, Moment, Who},
    scene::Draw,
    settings::Settings,
};

/// How close to the stage one has to stand.
const EARSHOT: f32 = 3.5;
/// Seconds that the note about another song stays.
const NOTE: f32 = 6.0;
/// Goes back on a wheel, as in the menus.
const CIRCLE: usize = 2;
const BLACK: Color = Color::srgb(0.10, 0.08, 0.17);
/// The label of each record.
const LABELS: [u32; 10] = [0xD98A4A, 0x7BC77E, 0xE8508C, 0x4CC3F2, 0xF5B82E, 0x9C7BFF, 0xFF8FA3, 0x6AD9C4, 0xE05A3C, 0xF0D9B5];

#[derive(Resource, Default)]
pub struct Dj {
    /// Without a server: what he plays for us alone.
    alone: Option<Show>,
    /// The step that the show is at. Alone it goes on while the game is paused, as the music does.
    clock: u32,
    pub open: bool,
    pick: usize,
    /// So that a press counts only once, also for the server.
    wait: f32,
    /// What was held in the last frame: up, down and back. And the mouse.
    held: [bool; 3],
    mouse: Vec2,
    /// What the note says, and since when.
    heard: Option<(Wish, u32)>,
    age: f32,
}

impl Dj {
    /// For a picture: with the list open, or only the note.
    pub fn pose(&mut self, open: bool) {
        self.alone = Some(Show { now: Wish { song: 3, player: NOBODY }, since: 0, next: if open { vec![Wish { song: 5, player: 1 }, Wish { song: 2, player: 0 }] } else { Vec::new() } });
        (self.open, self.pick, self.age) = (open, 4, 1.0);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Dj>().add_systems(Update, (keep, show).chain().after(Draw).in_set(Told));
}

fn is_there(game: &Game) -> bool {
    game.world.road == Road::CarMeet && !game.backdrop
}

/// What plays at the mall, if the player is there.
fn plays<'a>(game: &Game, session: &'a Session, dj: &'a Dj) -> Option<&'a Show> {
    session.room.as_ref().and_then(|r| r.dj.as_ref()).or(dj.alone.as_ref()).filter(|_| is_there(game))
}

/// The song that the music has to play, and when it began.
pub fn cue(game: &Game, session: &Session, dj: &Dj) -> Option<Cue> {
    let show = plays(game, session, dj)?;
    let steps = dj.clock.saturating_sub(show.since);
    let began = Instant::now().checked_sub(Duration::from_secs_f64(f64::from(steps) / f64::from(TICK_RATE)))?;
    Some(Cue { song: show.now.song, began })
}

/// On foot in front of the stage.
fn meets_him(game: &Game) -> bool {
    let booth = meet::BOOTH;
    let near = |f: &sim::Walker| f.act == Act::Free && ((f.x - booth.x).abs() - booth.half_width).max(0.0).hypot(((f.s - booth.s).abs() - booth.half_length).max(0.0)) < EARSHOT;
    is_there(game) && game.world.phase == Phase::Playing && !game.is_watching() && !game.onlooker && game.world.foot.as_ref().is_some_and(near)
}

pub fn prompt(game: &Game, dj: &Dj, names: Names) -> Option<String> {
    (meets_him(game) && !dj.open).then(|| format!("{} Ask DJ Mulligan for a song", names.hint(Action::Door)))
}

fn me(session: &Session) -> u8 {
    session.room.as_ref().map_or(0, |r| r.you)
}

/// Runs between the controls and the rules, and takes the controls from the walker while the list is open.
pub fn ask(
    (game, session, time): (Res<Game>, Res<Session>, Res<Time<Real>>),
    (menu, keys, mouse): (Res<Menu>, Res<ButtonInput<KeyCode>>, Query<&Window, With<PrimaryWindow>>),
    buttons: Query<(&Spot, &ComputedNode, &UiGlobalTransform)>,
    (mut dj, mut c): (ResMut<Dj>, ResMut<Controls>),
    mut barks: ResMut<Barks>,
    (mut requests, mut sounds): (MessageWriter<Request>, MessageWriter<UiSound>),
) {
    dj.wait = (dj.wait - time.delta_secs()).max(0.0);
    let ways = [[::wheel::D_PAD, pad::UP, pad::STICK_UP], [::wheel::D_PAD + 2, pad::DOWN, pad::STICK_DOWN], [CIRCLE, pad::B, pad::B]].map(|all| all.iter().any(|b| c.wheel.buttons.contains(b)));
    let held = std::mem::replace(&mut dj.held, ways);
    if !meets_him(&game) {
        dj.open = false;
        return;
    }
    if menu.open || game.paused || game.hands_off {
        return;
    }
    let door = c.newly(Action::Door);
    if !dj.open {
        if door && dj.wait == 0.0 {
            c.drive.door = false;
            c.sits = true;
            (dj.open, dj.wait) = (true, 0.3);
            sounds.write(UiSound::Confirm);
        }
        return;
    }
    // Whoever reads doesn't walk.
    c.sits = true;
    c.drive = sim::Input::default();
    // The D-pad is the way out of the car as well, up on a wheel and down on a gamepad, but here it goes up and down.
    let [up, down, back] = std::array::from_fn(|i| ways[i] && !held[i]);
    if door && !up && !down && dj.wait == 0.0 || back || keys.just_pressed(KeyCode::Backspace) {
        (dj.open, dj.wait) = (false, 0.3);
        sounds.write(UiSound::Back);
        return;
    }
    let up = up || keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::KeyW]);
    let down = down || keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::KeyS]);
    let before = dj.pick;
    dj.pick = (dj.pick + SONGS.len() + usize::from(down) - usize::from(up)) % SONGS.len();
    let at = mouse.iter().next().and_then(|w| w.physical_cursor_position());
    let over = at.and_then(|p| buttons.iter().find_map(|(spot, node, at)| match spot {
        Spot::Button(i) if Rect::from_center_size(at.translation, node.size).contains(p) => Some(usize::from(*i)),
        _ => None,
    }));
    if at.is_some_and(|p| p != dj.mouse) && let Some(i) = over {
        dj.pick = i.min(SONGS.len() - 1);
    }
    dj.mouse = at.unwrap_or(dj.mouse);
    if dj.pick != before {
        sounds.write(UiSound::Move);
    }
    let clicked = c.click && over.is_some();
    if !(clicked || c.confirm || keys.any_just_pressed([KeyCode::Enter, KeyCode::Space])) || dj.wait > 0.0 {
        return;
    }
    let wish = Wish { song: dj.pick as u8, player: me(&session) };
    if !plays(&game, &session, &dj).is_some_and(|show| show.may(wish)) {
        sounds.write(UiSound::Back);
        return;
    }
    if session.room.as_ref().is_some_and(|r| r.dj.is_some()) {
        requests.write(Request::Song(wish.song));
    } else if let Some(show) = &mut dj.alone {
        show.ask(wish);
    }
    barks.say(Who::Dj, Moment::Song);
    sounds.write(UiSound::Confirm);
    (dj.open, dj.wait) = (false, 0.5);
}

/// Goes on from song to song for whoever is there alone, and notices when another one begins.
fn keep((game, session, time): (Res<Game>, Res<Session>, Res<Time<Real>>), mut dj: ResMut<Dj>) {
    if !is_there(&game) {
        if dj.alone.is_some() || dj.heard.is_some() {
            *dj = Dj::default();
        }
        return;
    }
    let ours = (time.elapsed_secs_f64() * f64::from(TICK_RATE)) as u32;
    let dice = (scatter(time.elapsed().subsec_nanos() as i32, ours as i32).abs() * 1e6) as u32;
    if session.room.as_ref().is_some_and(|r| r.dj.is_some()) {
        (dj.alone, dj.clock) = (None, game.world.tick);
    } else {
        dj.clock = ours;
        dj.alone.get_or_insert_with(|| Show::new(ours, dice)).step(ours, dice);
    }
    let now = plays(&game, &session, &dj).map(|s| (s.now, s.since));
    if dj.heard != now {
        (dj.heard, dj.age) = (now, 0.0);
    }
    if !game.paused {
        dj.age += time.delta_secs();
    }
}

fn color(song: usize) -> Color {
    let c = LABELS[song % LABELS.len()];
    Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// A record with its label and the hole in the middle.
fn record(song: usize, size: f32) -> El {
    let center = |mut el: El| {
        (el.node.align_items, el.node.justify_content) = (AlignItems::Center, JustifyContent::Center);
        el
    };
    let groove = center(dot(size * 0.80, Color::srgb(0.20, 0.17, 0.30)));
    let inner = center(dot(size * 0.72, BLACK));
    center(dot(size, BLACK)).kids([groove.kids([inner.kids([center(dot(size * 0.44, color(song))).kids([dot(size * 0.10, BLACK)])])])])
}

fn name(session: &Session, player: u8) -> Option<String> {
    session.room.as_ref()?.players.iter().find(|p| p.id == player).map(|p| p.name.clone())
}

/// All songs, with what is on, what comes next, and who has asked for it.
fn list(dj: &Dj, show: &Show, session: &Session, own: bool, names: Names) -> El {
    let rows = SONGS.iter().enumerate().map(|(i, song)| {
        let picked = dj.pick == i;
        let place = show.next.iter().position(|w| usize::from(w.song) == i);
        let on = usize::from(show.now.song) == i;
        let free = !on && place.is_none();
        let state = match place {
            _ if on => format!("on now, {} left", crate::hurry::clock(show.ends().saturating_sub(dj.clock) as f32 / TICK_RATE as f32)),
            Some(at) => {
                let turn = if at == 0 { "next".into() } else { format!("no. {}", at + 1) };
                match show.next[at].player {
                    id if id == me(session) => format!("{turn}, yours"),
                    id => name(session, id).map_or(turn.clone(), |who| format!("{turn}, {who}")),
                }
            }
            None => String::new(),
        };
        let (ink, low) = if picked { (INK, INK) } else if free { (CREAM, DIM) } else { (DIM, DIM) };
        let mut row = line(12.0).kids([record(i, 30.0), bold(song.name, 21.0, ink), medium(song.kind, 16.0, low), spring(), medium(state, 16.0, if picked { INK } else { ACCENT })]);
        (row.node.height, row.node.padding) = (px(40), UiRect::axes(px(10), px(0)));
        (if picked { row.fill(ACCENT) } else { row }).spot(Spot::Button(i as u8))
    });
    let mine = show.next.iter().any(|w| w.player == me(session));
    let mut head = line(12.0).kids([bold("DJ Mulligan", 30.0, CREAM), spring(), medium(if own { "You hear your own music here" } else if mine { "You can change your mind" } else { "One song each" }, 17.0, DIM)]);
    head.node.margin = UiRect::bottom(px(6));
    // Esc is the menu.
    let back = if names.device == Device::Keyboard { names.hint(Action::Door) } else { names.back() };
    let mut foot = line(20.0).kids([medium(format!("{} Ask for it", names.confirm()), 17.0, DIM), medium(format!("{back} Leave"), 17.0, DIM)]);
    foot.node.margin = UiRect::top(px(8));
    let mut paper = column(2.0).fill(PANEL).edge(ACCENT).kids([head]).kids(rows).kids([foot]);
    (paper.node.padding, paper.node.border, paper.node.width) = (UiRect::new(px(18), px(18), px(10), px(12)), UiRect::left(px(6)), px(520));
    let node = Node { position_type: PositionType::Absolute, left: px(28), width: px(520), height: percent(100), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, ..default() };
    El::new(node).kids([paper])
}

/// Another song has begun.
fn note(show: &Show, session: &Session) -> El {
    let song = usize::from(show.now.song) % SONGS.len();
    let who = match show.now.player {
        NOBODY => None,
        id if id == me(session) => Some("for you".into()),
        id => name(session, id).map(|who| format!("for {who}")),
    };
    let low = who.map_or(SONGS[song].kind.into(), |who| format!("{}, {who}", SONGS[song].kind));
    let mut paper = line(14.0).fill(PANEL).edge(color(song)).kids([record(song, 46.0), column(0.0).kids([bold(SONGS[song].name, 23.0, CREAM), medium(low, 16.0, DIM)])]);
    (paper.node.padding, paper.node.border) = (UiRect::new(px(14), px(22), px(6), px(7)), UiRect::left(px(6)));
    (paper.node.position_type, paper.node.left, paper.node.top) = (PositionType::Absolute, px(28), px(24));
    El::new(Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }).kids([paper])
}

fn show(
    mut commands: Commands,
    (game, session, dj, menu): (Res<Game>, Res<Session>, Res<Dj>, Res<Menu>),
    (fonts, controls, settings, labels, ears): (Res<Fonts>, Res<Controls>, Res<Settings>, Res<Labels>, Res<Ears>),
    mut shown: Local<Option<(El, Entity)>>,
) {
    let own = ears.beat.is_own();
    let page = plays(&game, &session, &dj).filter(|_| !menu.open).and_then(|show| {
        if dj.open {
            return Some(list(&dj, show, &session, own, Names::new(&controls, &settings, &labels)));
        }
        // Not over the name of the place, and not about a song that isn't heard here.
        (!own && dj.age < NOTE && game.world.clock > crate::foot::WELCOME && settings.music > 0.0).then(|| note(show, &session))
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


#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MatchSetup, people::Dice};

    /// Down on the D-pad is also the way out of a car there, and once closed the list.
    #[test]
    fn a_gamepad_goes_through_the_songs_and_asks_for_one() {
        let mut app = App::new();
        let mut game = Game::new(MatchSetup { road: Road::CarMeet, ..default() }, default(), false);
        game.hands_off = false;
        game.world.phase = Phase::Playing;
        game.world.foot = Some(sim::Walker::at(meet::BOOTH.x, meet::BOOTH.s - 3.0, 0.0));
        app.insert_resource(game)
            .insert_resource(Menu::for_tests())
            .insert_resource(Controls::new(false))
            .insert_resource(Time::<Real>::default())
            .init_resource::<Session>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Dj>()
            .insert_resource(Barks::new(Dice::new()))
            .add_message::<Request>()
            .add_message::<UiSound>()
            .add_systems(Update, ask);
        app.world_mut().resource_mut::<Menu>().open = false;
        app.world_mut().resource_mut::<Dj>().alone = Some(Show { now: Wish { song: 0, player: NOBODY }, since: 0, next: Vec::new() });
        let mut before = None;
        let mut press = |button: Option<usize>| {
            let mut c = Controls::new(false);
            c.wheel.buttons.extend(button);
            c.confirm = button == Some(pad::A);
            if button == Some(pad::DOWN) && before != button {
                c.press(Action::Door);
            }
            before = button;
            app.insert_resource(c);
            app.world_mut().resource_mut::<Dj>().wait = 0.0;
            app.update();
            let dj = app.world().resource::<Dj>();
            (dj.open, dj.pick, dj.alone.as_ref().unwrap().next.len())
        };
        assert_eq!(press(Some(pad::DOWN)), (true, 0, 0));
        assert_eq!(press(None), (true, 0, 0));
        assert_eq!(press(Some(pad::DOWN)), (true, 1, 0));
        assert_eq!(press(Some(pad::DOWN)), (true, 1, 0), "held");
        assert_eq!(press(Some(pad::STICK_DOWN)).1, 1, "still down");
        press(None);
        assert_eq!(press(Some(pad::STICK_DOWN)), (true, 2, 0));
        assert_eq!(press(Some(pad::UP)), (true, 1, 0));
        assert_eq!(press(Some(pad::A)), (false, 1, 1));
        press(Some(pad::DOWN));
        assert_eq!(press(Some(pad::B)), (false, 1, 1));
    }
}
