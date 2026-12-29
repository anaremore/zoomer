//! Asking DJ Mulligan for a song, or tipping him: the list one gets at his stage, what is on it, and the note when another
//! song begins. `protocol::dj` has the songs, the rules and the prices. With others the server keeps the line, and alone
//! this does. A tip is paid here once he has taken it, and never before.

use std::time::{Duration, Instant};

use bevy::{prelude::*, window::PrimaryWindow};
use protocol::{NOBODY, dj::{Favor, QUIET, REST, SONGS, Show, Tip, Wish}};
use sim::{Act, Phase, Road, TICK_RATE, meet};

use crate::{
    Game,
    art::scatter,
    audio::{Cue, Ears, UiSound},
    binds::{Action, Labels, Names, Press},
    clips::Told,
    finale::thousands,
    hud::{ACCENT, CREAM, DIM, PANEL},
    input::{Controls, Device, pad},
    menu::{INK, Menu, ui::{El, Fonts, Spot, bold, column, dot, line, medium, spring}},
    net::{Request, Session},
    people::{barks::{Barks, Moment, Who}, gestures::Gesture},
    scene::Draw,
    settings::Settings,
};

/// How close to the stage one has to stand.
const EARSHOT: f32 = 3.5;
/// Seconds that the note about another song stays.
const NOTE: f32 = 6.0;
/// Seconds until a tip counts as turned down if the server says nothing about it.
const PATIENCE: f32 = 6.0;
/// The row to stop him, after all songs.
const STOP: usize = SONGS.len();
/// The two buttons of the chosen row.
const ASK: u8 = 100;
const TIP: u8 = 101;
/// Goes back on a wheel, as in the menus.
const CIRCLE: usize = 2;
/// How wide the list is.
const WIDE: f32 = 560.0;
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
    /// Whether the tip is chosen there, and not just asking.
    tips: bool,
    /// The tip that he hasn't taken yet, and since when one is known that he won't take.
    asked: Option<Asked>,
    refused: Option<(Favor, f32)>,
    /// So that a press counts only once, also for the server.
    wait: f32,
    /// What was held in the last frame: up, right, down, left and back. And the mouse.
    held: [bool; 5],
    mouse: Vec2,
    /// What the note says, and since when.
    heard: Option<(Wish, u32)>,
    age: f32,
}

struct Asked {
    favor: Favor,
    /// The last one that he had taken by then. The same again is no answer.
    before: Option<Tip>,
    age: f32,
}

impl Dj {
    /// For a picture: 1 the note about a song, 2 the list, 3 with the tip chosen, 4 while he is quiet. 5 to 7 are the notes
    /// about a tip for a song, for quiet, and one that he didn't take.
    pub fn pose(&mut self, which: u8) {
        let (open, quiet) = ((2..=4).contains(&which), matches!(which, 4 | 6));
        let since = self.clock.saturating_sub(25 * TICK_RATE);
        let tip = match which {
            4 | 6 => Some(Favor::Stop),
            5 => Some(Favor::Play(3)),
            _ => None,
        };
        let next = if open { vec![Wish { song: 5, player: 1 }, Wish { song: 2, player: 0 }] } else { Vec::new() };
        self.alone = Some(Show { now: Wish { song: 3, player: if which == 5 { 0 } else { NOBODY } }, quiet, since, tip: tip.map(|favor| Tip { player: 0, favor, at: since }), woke: None, next });
        self.refused = (which == 7).then_some((Favor::Play(4), 1.0));
        (self.open, self.pick, self.tips, self.age) = (open, if which == 4 { STOP } else { 4 }, which == 3, 1.0);
    }

    /// What came of the tip that was asked for: he took it, and it has to be paid now, or he didn't, and it costs nothing.
    /// Also after a lost connection, as the server says what he took last.
    fn answer(&mut self, show: &Show, you: u8, no: bool, dt: f32) -> Option<Result<Favor, Favor>> {
        let asked = self.asked.as_mut()?;
        asked.age += dt;
        let favor = asked.favor;
        let taken = show.tip != asked.before && show.tip.is_some_and(|t| (t.player, t.favor) == (you, favor));
        let over = taken || no || asked.age > PATIENCE;
        if over {
            self.asked = None;
        }
        over.then_some(if taken { Ok(favor) } else { Err(favor) })
    }

    /// What the chosen row is about.
    fn favor(&self) -> Favor {
        if self.pick == STOP { Favor::Stop } else { Favor::Play(self.pick as u8) }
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

/// Whether he is quiet, so that nobody dances, and what he does about a tip: which gesture, and for how many seconds so far.
pub fn mood(game: &Game, session: &Session, dj: &Dj) -> (bool, Option<(Gesture, f32)>) {
    let Some(show) = plays(game, session, dj) else { return (false, None) };
    let with = show.tipped().map(|t| (if t.favor == Favor::Stop { Gesture::Shrug } else { Gesture::ThumbsUp }, dj.clock.saturating_sub(t.at) as f32 / TICK_RATE as f32));
    (show.quiet, with)
}

/// The song that the music has to play, or none, and when it began.
pub fn cue(game: &Game, session: &Session, dj: &Dj) -> Option<Cue> {
    let show = plays(game, session, dj)?;
    let steps = dj.clock.saturating_sub(show.since);
    let began = Instant::now().checked_sub(Duration::from_secs_f64(f64::from(steps) / f64::from(TICK_RATE)))?;
    Some(Cue { song: (!show.quiet).then_some(show.now.song), began, cut: show.tipped().is_some() })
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
    (game, session, settings, time): (Res<Game>, Res<Session>, Res<Settings>, Res<Time<Real>>),
    (menu, keys, mouse): (Res<Menu>, Res<ButtonInput<KeyCode>>, Query<&Window, With<PrimaryWindow>>),
    buttons: Query<(&Spot, &ComputedNode, &UiGlobalTransform)>,
    (mut dj, mut c): (ResMut<Dj>, ResMut<Controls>),
    mut barks: ResMut<Barks>,
    (mut requests, mut sounds): (MessageWriter<Request>, MessageWriter<UiSound>),
) {
    dj.wait = (dj.wait - time.delta_secs()).max(0.0);
    let ways = [[::wheel::D_PAD, pad::UP, pad::STICK_UP], [::wheel::D_PAD + 1, pad::RIGHT, pad::STICK_RIGHT], [::wheel::D_PAD + 2, pad::DOWN, pad::STICK_DOWN], [::wheel::D_PAD + 3, pad::LEFT, pad::STICK_LEFT], [CIRCLE, pad::B, pad::B]].map(|all| all.iter().any(|b| c.wheel.buttons.contains(b)));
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
            (dj.open, dj.tips, dj.wait) = (true, false, 0.3);
            sounds.write(UiSound::Confirm);
        }
        return;
    }
    // Whoever reads doesn't walk.
    c.sits = true;
    c.drive = sim::Input::default();
    // The D-pad is the way out of the car as well, up on a wheel and down on a gamepad, but here it goes up and down.
    let [up, right, down, left, back] = std::array::from_fn(|i| ways[i] && !held[i]);
    if door && !up && !down && dj.wait == 0.0 || back || keys.just_pressed(KeyCode::Backspace) {
        (dj.open, dj.wait) = (false, 0.3);
        sounds.write(UiSound::Back);
        return;
    }
    let up = up || keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::KeyW]);
    let down = down || keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::KeyS]);
    let left = left || keys.any_just_pressed([KeyCode::ArrowLeft, KeyCode::KeyA]);
    let right = right || keys.any_just_pressed([KeyCode::ArrowRight, KeyCode::KeyD]);
    let Some(show) = plays(&game, &session, &dj).cloned() else { return };
    let before = (dj.pick, dj.tips);
    dj.pick = (dj.pick + STOP + 1 + usize::from(down) - usize::from(up)) % (STOP + 1);
    // Whoever goes on to another row has to choose to pay anew.
    dj.tips = dj.pick == before.0 && if left == right { dj.tips } else { right && show.could(dj.favor()) };
    let at = mouse.iter().next().and_then(|w| w.physical_cursor_position());
    // The two buttons lie on a row, and come before it.
    let over = at.and_then(|p| buttons.iter().filter_map(|(spot, node, at)| match spot {
        Spot::Button(i) if Rect::from_center_size(at.translation, node.size).contains(p) => Some(*i),
        _ => None,
    }).max());
    if at.is_some_and(|p| p != dj.mouse) && let Some(i) = over {
        dj.pick = if i < ASK { usize::from(i).min(STOP) } else { dj.pick };
        dj.tips = i == TIP;
    }
    dj.mouse = at.unwrap_or(dj.mouse);
    if (dj.pick, dj.tips) != before {
        sounds.write(UiSound::Move);
    }
    let clicked = over.filter(|_| c.click);
    if !(clicked.is_some() || c.confirm || keys.any_just_pressed([KeyCode::Enter, KeyCode::Space])) || dj.wait > 0.0 {
        return;
    }
    let (favor, you) = (dj.favor(), me(&session));
    let server = session.room.as_ref().is_some_and(|r| r.dj.is_some());
    // A click beside the button never pays.
    if clicked.map_or(dj.tips, |i| i == TIP) {
        // The list says why not. And what is in a room without a show will be the server's in a moment.
        let may = show.could(favor) && show.rests(dj.clock, favor) == 0 && settings.spendable() >= favor.price();
        if !may || dj.asked.is_some() || session.reconnecting || !server && session.room.is_some() {
            sounds.write(UiSound::Back);
            return;
        }
        (dj.asked, dj.refused) = (Some(Asked { favor, before: show.tip, age: 0.0 }), None);
        let step = dj.clock;
        if server {
            requests.write(Request::Tip(favor));
        } else if let Some(show) = &mut dj.alone {
            show.take(step, you, favor);
        }
    } else if dj.pick < STOP && show.may(Wish { song: dj.pick as u8, player: you }) {
        let wish = Wish { song: dj.pick as u8, player: you };
        if server {
            requests.write(Request::Song(wish.song));
        } else if let Some(show) = &mut dj.alone {
            show.ask(wish);
        }
        barks.say(Who::Dj, Moment::Song);
    } else {
        // There is only the tip then, which takes a second press.
        dj.tips = show.could(favor);
        sounds.write(if dj.tips { UiSound::Move } else { UiSound::Back });
        return;
    }
    sounds.write(UiSound::Confirm);
    (dj.open, dj.wait) = (false, 0.5);
}

/// Goes on from song to song for whoever is there alone, notices when another one begins, and pays for a tip.
fn keep((game, time): (Res<Game>, Res<Time<Real>>), mut session: ResMut<Session>, mut dj: ResMut<Dj>, mut settings: ResMut<Settings>, mut barks: ResMut<Barks>) {
    let no = session.no_tip;
    if no {
        session.no_tip = false;
    }
    if !is_there(&game) {
        if dj.alone.is_some() || dj.heard.is_some() || dj.asked.is_some() {
            *dj = Dj::default();
        }
        if settings.tipping != 0 {
            settings.tipping = 0;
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
    // While the line is gone nobody can know.
    let dt = if session.reconnecting { 0.0 } else { time.delta_secs() };
    let show = plays(&game, &session, &dj).cloned();
    match show.as_ref().and_then(|show| dj.answer(show, me(&session), no, dt)) {
        Some(Ok(favor)) => {
            settings.style_points = settings.style_points.saturating_sub(favor.price());
            barks.say(Who::Dj, if favor == Favor::Stop { Moment::Hush } else { Moment::Tip });
        }
        Some(Err(favor)) => dj.refused = Some((favor, 0.0)),
        None => {}
    }
    // The shop can't have what he is offered.
    let offered = dj.asked.as_ref().map_or(0, |a| a.favor.price());
    if settings.tipping != offered {
        settings.tipping = offered;
    }
    let now = show.map(|s| (s.now, s.since));
    if dj.heard != now {
        (dj.heard, dj.age) = (now, 0.0);
    }
    if !game.paused {
        dj.age += time.delta_secs();
        dj.refused = dj.refused.map(|(favor, age)| (favor, age + time.delta_secs())).filter(|r| r.1 < NOTE);
    }
}

fn color(song: usize) -> Color {
    let c = LABELS[song % LABELS.len()];
    Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

fn center(mut el: El) -> El {
    (el.node.align_items, el.node.justify_content) = (AlignItems::Center, JustifyContent::Center);
    el
}

/// The sign for stop, as large as a record.
fn stopped(size: f32) -> El {
    let square = El::new(Node { width: px(size * 0.36), height: px(size * 0.36), ..default() }).fill(CREAM);
    center(dot(size, BLACK)).kids([square])
}

/// A record with its label and the hole in the middle.
fn record(song: usize, size: f32) -> El {
    let groove = center(dot(size * 0.80, Color::srgb(0.20, 0.17, 0.30)));
    let inner = center(dot(size * 0.72, BLACK));
    center(dot(size, BLACK)).kids([groove.kids([inner.kids([center(dot(size * 0.44, color(song))).kids([dot(size * 0.10, BLACK)])])])])
}

fn name(session: &Session, player: u8) -> Option<String> {
    session.room.as_ref()?.players.iter().find(|p| p.id == player).map(|p| p.name.clone())
}

fn seconds(steps: u32) -> f32 {
    steps as f32 / TICK_RATE as f32
}

/// One of the two things that can be done about the chosen row, which is amber.
fn chip(which: u8, text: String, on: bool, can: bool) -> El {
    let node = Node { padding: UiRect::axes(px(9), px(1)), border: UiRect::all(px(2)), ..default() };
    let ink = if on { if can { ACCENT } else { DIM } } else { INK.with_alpha(if can { 1.0 } else { 0.45 }) };
    let el = El::new(node).edge(if on { INK } else { ink }).kids([bold(text, 17.0, ink)]).spot(Spot::Button(which));
    if on { el.fill(INK) } else { el }
}

/// One line about what is chosen: what it does, or why it can't be had now.
fn about(dj: &Dj, show: &Show, you: u8, points: u32) -> String {
    let favor = dj.favor();
    let rests = show.rests(dj.clock, favor);
    if !show.could(favor) {
        return if favor == Favor::Stop { "He is quiet already" } else { "It is on already" }.into();
    }
    if dj.tips {
        return match favor.price().checked_sub(points) {
            Some(short) if short > 0 => format!("{} points to go", thousands(short)),
            _ if rests > REST => format!("He has only just begun again. {} until he stops", crate::hurry::clock(seconds(rests))),
            _ if rests > 0 => format!("He takes the next tip in {:.0} s", seconds(rests).ceil()),
            _ if favor == Favor::Stop => "Quiet for everybody here".into(),
            _ => "Plays right away, for everybody here".into(),
        };
    }
    match favor {
        Favor::Stop => "Quiet for everybody here",
        Favor::Play(song) if !show.may(Wish { song, player: you }) => "In line already. A tip plays it right away",
        _ if show.next.iter().any(|w| w.player == you) => "Free. It takes the place of your other song",
        _ if show.quiet => "Free. It waits for the end of the quiet",
        _ => "Free. It waits for its turn",
    }.into()
}

/// All songs, with what is on, what comes next, and who has asked for it. And what a tip does.
fn list(dj: &Dj, show: &Show, session: &Session, points: u32, own: bool, names: Names) -> El {
    let tip = |favor: Favor| chip(TIP, format!("Tip {}", thousands(favor.price())), dj.tips, show.rests(dj.clock, favor) == 0 && points >= favor.price());
    let left = crate::hurry::clock(seconds(show.ends().saturating_sub(dj.clock)));
    let framed = |i: usize, mut row: El| {
        (row.node.height, row.node.padding) = (px(40), UiRect::axes(px(10), px(0)));
        (if dj.pick == i { row.fill(ACCENT) } else { row }).spot(Spot::Button(i as u8))
    };
    let rows = SONGS.iter().enumerate().map(|(i, song)| {
        let picked = dj.pick == i;
        let place = show.next.iter().position(|w| usize::from(w.song) == i);
        let on = show.plays(i as u8);
        let free = !on && place.is_none();
        let state = match place {
            _ if on => format!("on now, {left} left"),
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
        // Whose it is needs the room that is left beside the button.
        let kind = (!picked || free || on).then(|| medium(song.kind, 16.0, low));
        let row = line(12.0).kids([record(i, 30.0), bold(song.name, 21.0, ink)]).kids(kind).kids([spring(), medium(state, 16.0, if picked { INK } else { ACCENT })]);
        let row = row.kids((picked && free).then(|| chip(ASK, "Ask".into(), !dj.tips, true)));
        framed(i, row.kids((picked && !on).then(|| tip(Favor::Play(i as u8)))))
    });
    let stop = {
        let (picked, price) = (dj.pick == STOP, thousands(Favor::Stop.price()));
        let (ink, low) = if picked { (INK, INK) } else if show.quiet { (DIM, DIM) } else { (CREAM, DIM) };
        let row = line(12.0).kids([stopped(30.0), bold("Stop the music", 21.0, ink), medium(format!("{} minutes of quiet", QUIET / TICK_RATE / 60), 16.0, low), spring()]);
        let mut row = framed(STOP, row.kids([match () {
            _ if show.quiet => medium(format!("{left} left"), 16.0, if picked { INK } else { ACCENT }),
            _ if picked => tip(Favor::Stop),
            _ => medium(format!("Tip {price}"), 16.0, DIM),
        }]));
        row.node.margin = UiRect::top(px(6));
        row
    };
    let mine = show.next.iter().any(|w| w.player == me(session));
    let mut head = line(12.0).kids([bold("DJ Mulligan", 30.0, CREAM), spring(), medium(if own { "You hear your own music here" } else if mine { "You can change your mind" } else { "One song each" }, 17.0, DIM)]);
    head.node.margin = UiRect::bottom(px(6));
    // Esc is the menu.
    let mut why = line(12.0).kids([medium(about(dj, show, me(session), points), 17.0, CREAM), spring(), medium(format!("{} points", thousands(points)), 17.0, DIM)]);
    why.node.margin = UiRect::top(px(8));
    let sides = match names.device {
        Device::Keyboard => [Press::Key(KeyCode::ArrowLeft), Press::Key(KeyCode::ArrowRight)],
        Device::Gamepad => [Press::Button(pad::LEFT), Press::Button(pad::RIGHT)],
        Device::Wheel => [Press::Button(::wheel::D_PAD + 3), Press::Button(::wheel::D_PAD + 1)],
    }.map(|p| names.marked(names.device, p)).join(" ");
    let back = if names.device == Device::Keyboard { names.hint(Action::Door) } else { names.back() };
    let does = if dj.tips || dj.pick == STOP { "Tip him" } else { "Ask for it" };
    // Nothing to tip him for while he is quiet already.
    let does = (dj.pick < STOP || show.could(Favor::Stop)).then(|| format!("{} {does}", names.confirm()));
    let mut foot = line(20.0).kids(does.into_iter().chain([format!("{sides} Ask or tip"), format!("{back} Leave")]).map(|text| medium(text, 17.0, DIM)));
    foot.node.margin = UiRect::top(px(4));
    let mut paper = column(2.0).fill(PANEL).edge(ACCENT).kids([head]).kids(rows).kids([stop, why, foot]);
    (paper.node.padding, paper.node.border, paper.node.width) = (UiRect::new(px(18), px(18), px(10), px(12)), UiRect::left(px(6)), px(WIDE));
    let node = Node { position_type: PositionType::Absolute, left: px(28), width: px(WIDE), height: percent(100), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, ..default() };
    El::new(node).kids([paper])
}

/// Another song has begun, or he is quiet, and who has tipped him for that.
fn note(dj: &Dj, show: &Show, session: &Session) -> El {
    if let Some((favor, _)) = dj.refused {
        return slip(DIM, stopped(46.0), "He didn't take your tip".into(), format!("You keep your {} points", thousands(favor.price())));
    }
    let song = usize::from(show.now.song) % SONGS.len();
    let tipped = show.tipped().map(|t| match name(session, t.player) {
        _ if t.player == me(session) => format!("you tipped him {}", thousands(t.favor.price())),
        Some(who) => format!("{who} tipped him"),
        None => "somebody tipped him".into(),
    });
    if show.quiet {
        let left = crate::hurry::clock(seconds(show.ends().saturating_sub(dj.clock)));
        return slip(DIM, stopped(46.0), "Quiet".into(), format!("{left} left, {}", tipped.unwrap_or_default()));
    }
    let who = match show.now.player {
        NOBODY => None,
        id if id == me(session) => Some("for you".into()),
        id => name(session, id).map(|who| format!("for {who}")),
    };
    let low = tipped.or(who).map_or(SONGS[song].kind.into(), |who| format!("{}, {who}", SONGS[song].kind));
    slip(color(song), record(song, 46.0), SONGS[song].name.into(), low)
}

fn slip(edge: Color, sign: El, title: String, low: String) -> El {
    let mut paper = line(14.0).fill(PANEL).edge(edge).kids([sign, column(0.0).kids([bold(title, 23.0, CREAM), medium(low, 16.0, DIM)])]);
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
            return Some(list(&dj, show, &session, settings.style_points, own, Names::new(&controls, &settings, &labels)));
        }
        // Not over the name of the place, and not about a song that isn't heard here.
        let news = !own && dj.age < NOTE && game.world.clock > crate::foot::WELCOME && settings.music > 0.0;
        (news || dj.refused.is_some()).then(|| note(&dj, show, &session))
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
            .insert_resource(Settings { style_points: 400, ..default() })
            .init_resource::<Session>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Dj>()
            .insert_resource(Barks::new(Dice::new()))
            .init_resource::<Labels>()
            .add_message::<Request>()
            .add_message::<UiSound>()
            .add_systems(Update, (ask, keep).chain());
        app.world_mut().resource_mut::<Menu>().open = false;
        app.world_mut().resource_mut::<Dj>().alone = Some(Show { now: Wish { song: 0, player: NOBODY }, quiet: false, since: 0, tip: None, woke: None, next: Vec::new() });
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
        // A tip only for whoever goes over to it, and only one of the two that they can pay.
        press(Some(pad::DOWN));
        press(None);
        press(Some(pad::A));
        press(None);
        assert_eq!(press(Some(pad::A)), (false, 1, 0));
        press(None);
        press(Some(pad::DOWN));
        press(None);
        press(Some(pad::UP));
        press(None);
        assert_eq!(press(Some(pad::UP)), (true, STOP, 0));
        press(Some(pad::RIGHT));
        assert_eq!(press(Some(pad::A)), (true, STOP, 0));
        assert_eq!(app.world().resource::<Settings>().style_points, 150);
    }

    /// Only what he took is paid, once, whatever gets lost on the way.
    #[test]
    fn a_tip_that_was_not_taken_costs_nothing() {
        let mut show = Show::new(0, 0);
        let mut dj = Dj::default();
        let ask = |dj: &mut Dj, show: &Show, favor| dj.asked = Some(Asked { favor, before: show.tip, age: 0.0 });
        ask(&mut dj, &show, Favor::Stop);
        // Somebody else was faster, with the same.
        assert!(show.take(100, 1, Favor::Stop));
        assert_eq!(dj.answer(&show, 0, false, 0.1), None);
        assert_eq!(dj.answer(&show, 0, true, 0.1), Some(Err(Favor::Stop)));
        // The news of it comes late, after the line was gone, and counts once.
        ask(&mut dj, &show, Favor::Play(4));
        assert_eq!(dj.answer(&show, 0, false, 0.0), None);
        assert!(show.take(90_000, 0, Favor::Play(4)));
        assert_eq!(dj.answer(&show, 0, false, 0.0), Some(Ok(Favor::Play(4))));
        assert_eq!(dj.answer(&show, 0, false, 0.0), None);
        // Nobody ever answers, and the tip before was the same.
        ask(&mut dj, &show, Favor::Play(4));
        assert_eq!(dj.answer(&show, 0, false, 1.0), None);
        assert_eq!(dj.answer(&show, 0, false, PATIENCE), Some(Err(Favor::Play(4))));
    }
}
