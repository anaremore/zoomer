//! F10, or what the player chose instead, saves the last seconds as a short video.
//!
//! Nothing films the screen. While somebody plays, only what the world was like is kept, as for
//! the film of a crash. The video is drawn from that later, at a quiet moment: see `draw`. Then
//! `pack` makes a file of it on a thread of its own, with the encoder of the system.

mod cut;
mod draw;
#[cfg(not(any(windows, target_os = "macos")))]
mod elsewhere;
mod gif;
#[cfg(target_os = "macos")]
mod mac;
mod mp4;
mod pack;
mod rehearsal;
mod title;
#[cfg(windows)]
mod windows;

use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
};

use bevy::prelude::*;
use sim::{Event, TICK_RATE};

use crate::{
    Burst, Game,
    audio::{
        GameEvent, UiSound,
        tape::{Note, Tape},
    },
    binds::{Action, Labels, Names},
    chat::Chat,
    emotes::Emotes,
    film,
    input::Controls,
    menu::Menu,
    net::{Room, Session, Status},
    photo,
    ragdoll::Falls,
    settings::{Screen, Settings},
    shop::Wear,
    signals::Signals,
};
use cut::{AFTER, Cut, LENGTH, Moment, RUN_UP};
pub use draw::{Cast, Told, begin, is_drawing};
pub use rehearsal::folder as rehearsal_folder;

/// Steps between two frames. The rest is blended.
const EVERY: u32 = TICK_RATE / 60;
/// More of them can't wait to be drawn. Each may hold on to a few megabytes.
const WAITING: usize = 3;

/// All there was to see and hear at one moment.
pub struct Kept {
    /// Seconds played since the game was started.
    at: f64,
    scene: film::Frame,
    events: Vec<Event>,
    bursts: Vec<Burst>,
    notes: Vec<Note>,
    signals: Signals,
    emotes: Emotes,
    /// What everybody had on, as at a meet they may come back in another car.
    wears: Vec<(u8, Wear)>,
    /// Shaking, scraping, and how gray it is.
    feel: [f32; 3],
    /// We only watched somebody else.
    onlooker: bool,
    /// Which traffic it is, and where the endless highway began.
    seed: u64,
    density: usize,
    begins: u8,
}

#[derive(Resource)]
pub struct Clips {
    /// Where they go. Without a folder there are none.
    folder: Option<PathBuf>,
    clock: f64,
    ring: VecDeque<Arc<Kept>>,
    moments: VecDeque<Moment>,
    /// Since the last frame.
    events: Vec<Event>,
    bursts: Vec<Burst>,
    /// How fast we were then, and from where the ball was hit last.
    speed: f32,
    hit_from: Option<(f32, f32)>,
    /// The best of this round, and what will be once a little more of it is there.
    best: Option<Cut>,
    better: Option<Moment>,
    /// When somebody asked for one, and the real seconds since.
    asked: Option<(f64, f32)>,
    waiting: VecDeque<Cut>,
    /// The file that was saved last, while the note about it is up.
    last: Option<PathBuf>,
    done: Sender<pack::Saved>,
    saved: Mutex<Receiver<pack::Saved>>,
    /// One is being packed.
    busy: bool,
}

/// `folder` is for automated runs, which leave the player's pictures alone.
pub fn plugin(app: &mut App, automated: bool, folder: Option<PathBuf>) {
    let folder = if automated { folder } else { photo::usual_folder() };
    let (done, saved) = channel();
    app.insert_resource(Clips {
        folder,
        clock: 0.0,
        ring: default(),
        moments: default(),
        events: vec![],
        bursts: vec![],
        speed: 0.0,
        hit_from: None,
        best: None,
        better: None,
        asked: None,
        waiting: default(),
        last: None,
        done,
        saved: Mutex::new(saved),
        busy: false,
    })
    .add_systems(Update, (tell, take).chain().after(crate::input::read));
    draw::plugin(app);
    rehearsal::plugin(app);
}

/// Writes down what the world is like. Before the film of a crash puts another in its place.
pub fn keep(
    (game, session, settings): (Res<Game>, Res<Session>, Res<Settings>),
    (signals, emotes, screen, falls): (Res<Signals>, Res<Emotes>, Res<State<Screen>>, Res<Falls>),
    time: Res<Time<Real>>,
    mut happened: MessageReader<GameEvent>,
    mut tape: ResMut<Tape>,
    mut clips: ResMut<Clips>,
) {
    let clips = &mut *clips;
    let w = &game.world;
    let on = clips.folder.is_some() && *screen.get() == Screen::Playing && !game.backdrop && game.intro().is_none();
    if on {
        let before = clips.moments.len();
        for GameEvent(event) in happened.read() {
            if let Event::Hit(_) = event {
                // It has hardly left since.
                clips.hit_from = Some((w.ball.pos.x, w.ball.pos.s));
            }
            let at = clips.clock + 1.0 / 60.0;
            if let Some((score, about, what)) = cut::judge(event, w, clips.speed, clips.hit_from, settings.units) {
                clips.moments.push_back(Moment { at, score, about, what });
            }
            clips.events.push(*event);
        }
        // Said by nobody else, as the server decides it.
        let ending = |w: &sim::World| w.chase.and_then(|c| c.ending);
        if let (Some(how), Some(last)) = (ending(w), clips.ring.back()) && ending(&last.scene.world).is_none() {
            let (at, what) = (clips.clock + 1.0 / 60.0, cut::ending(how).into());
            clips.moments.push_back(Moment { at, score: 97.0, about: cut::About::Car, what });
        }
        for m in clips.moments.iter().skip(before) {
            let most = clips.better.as_ref().map(|m| m.score).or(clips.best.as_ref().and_then(|c| Some(c.moment.as_ref()?.score)));
            if most.is_none_or(|most| m.score > most) {
                clips.better = Some(m.clone());
            }
        }
        clips.bursts.extend_from_slice(&game.bursts);
    } else {
        happened.clear();
        drop(tape.take());
    }
    let passed = clips.ring.back().map_or(EVERY, |f| w.tick.wrapping_sub(f.scene.world.tick));
    // Backwards is another round, or another run.
    let anew = passed > TICK_RATE;
    if on && passed >= EVERY {
        if clips.ring.back().is_some_and(|f| (f.scene.world.road, f.scene.world.mode) != (w.road, w.mode)) {
            clips.forget();
        }
        if anew && matches!(w.phase, sim::Phase::Ready(_)) {
            (clips.best, clips.better) = (None, None);
        }
        clips.clock += if anew { 1.0 / 60.0 } else { f64::from(passed) / f64::from(TICK_RATE) };
        clips.speed = w.car.speed.abs();
        clips.ring.push_back(Arc::new(Kept {
            at: clips.clock,
            scene: film::Frame { world: w.clone(), remotes: session.remotes.clone() }.as_seen(&falls),
            events: std::mem::take(&mut clips.events),
            bursts: std::mem::take(&mut clips.bursts),
            notes: tape.take().collect(),
            signals: *signals,
            emotes: emotes.clone(),
            wears: session.room.as_ref().map(Room::wears).unwrap_or_default(),
            feel: [game.shake, game.scraping, game.gray],
            onlooker: game.onlooker,
            seed: game.seed,
            density: game.density,
            begins: game.begins,
        }));
        let old = clips.clock - LENGTH - RUN_UP - 0.2;
        while clips.ring.front().is_some_and(|f| f.at < old) {
            clips.ring.pop_front();
        }
        while clips.moments.front().is_some_and(|m| m.at < old) {
            clips.moments.pop_front();
        }
    }
    let room = session.room.as_ref().filter(|_| session.status == Status::Playing);
    let stands = !on || game.pace() == 0.0;
    if clips.better.as_ref().is_some_and(|m| stands || clips.clock >= m.at + AFTER) {
        clips.better = None;
        clips.best = Cut::new(&clips.ring, &clips.moments, clips.clock, room);
    }
    let Some((at, waited)) = &mut clips.asked else { return };
    *waited += time.delta_secs();
    // The world may be slow by now, or stand still.
    if stands || clips.clock >= *at + AFTER || *waited > 2.5 {
        clips.asked = None;
        let cut = Cut::new(&clips.ring, &clips.moments, clips.clock, room);
        clips.waiting.extend(cut);
    }
}

impl Clips {
    fn forget(&mut self) {
        self.ring.clear();
        self.moments.clear();
        (self.best, self.better, self.hit_from) = (None, None, None);
    }
}

#[derive(Component)]
struct Line(f32);

fn take(
    mut commands: Commands,
    (controls, chat, game, session): (Res<Controls>, Res<Chat>, Res<Game>, Res<Session>),
    mut menu: ResMut<Menu>,
    typed: Res<ButtonInput<KeyCode>>,
    mut clips: ResMut<Clips>,
    lines: Query<Entity, With<Line>>,
    mut sounds: MessageWriter<UiSound>,
) {
    let writes = chat.busy || menu.typing().is_some();
    let pressed = controls.newly(Action::Clip) && !menu.asks() && !photo::is_for_text(writes, &typed);
    let chosen = std::mem::take(&mut menu.bypass_change_detection().saves_clip);
    if !(pressed || chosen) || clips.folder.is_none() {
        return;
    }
    let rests = menu.open || game.pace() == 0.0 || session.status == Status::Results;
    if let Some(path) = clips.last.clone().filter(|_| rests && pressed) {
        sounds.write(UiSound::Confirm);
        reveal(&path);
        return;
    }
    let clips = &mut *clips;
    // Of a round that is over it is the best of it, otherwise what has just happened.
    let over = game.world.phase == sim::Phase::Done || session.status == Status::Results;
    let text = if clips.waiting.len() >= WAITING {
        "Three clips are waiting already. Take a break and they get made"
    } else if clips.asked.is_some() {
        return;
    } else if let Some(cut) = clips.best.take_if(|_| over && rests) {
        clips.waiting.push_back(cut);
        "Making a clip"
    } else if clips.ring.len() < 2 * 60 {
        "Nothing to make a clip of yet"
    } else {
        clips.asked = Some((clips.clock, 0.0));
        if rests { "Making a clip" } else { "Got it. The clip gets made at the next break" }
    };
    sounds.write(UiSound::Confirm);
    clips.last = None;
    lines.iter().for_each(|line| commands.entity(line).despawn());
    commands.spawn((Line(2.5), photo::note(text.into())));
}

fn tell(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (controls, labels, settings): (Res<Controls>, Res<Labels>, Res<Settings>),
    mut clips: ResMut<Clips>,
    mut lines: Query<(Entity, &mut Line)>,
) {
    for (entity, mut line) in &mut lines {
        line.0 -= time.delta_secs();
        if line.0 <= 0.0 {
            commands.entity(entity).despawn();
            clips.last = None;
        }
    }
    let Some(saved) = clips.saved.lock().ok().and_then(|saved| saved.try_recv().ok()) else { return };
    clips.busy = false;
    lines.iter().for_each(|(entity, _)| commands.entity(entity).try_despawn());
    let (text, seconds) = match &saved {
        Ok(path) => {
            let names = Names::new(&controls, &settings, &labels);
            let more = names.one(Action::Clip).map_or(String::new(), |key| format!("   {key} Show the file"));
            (format!("Clip saved: {}{more}", photo::short(path)), 7.0)
        }
        Err(_) => ("The clip could not be saved".into(), 3.0),
    };
    clips.last = saved.ok();
    commands.spawn((Line(seconds), photo::note(text)));
}

/// Opens the folder with the file picked, from where it can be copied or dragged into a chat.
fn reveal(path: &Path) {
    let mut command;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command = Command::new("explorer.exe");
        // It reads its line in a way of its own, and names of files have no quotes in them.
        command.raw_arg(format!("/select,\"{}\"", path.display()));
    }
    #[cfg(target_os = "macos")]
    {
        command = Command::new("open");
        command.arg("-R").arg(path);
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        command = Command::new("xdg-open");
        command.arg(path.parent().unwrap_or(path));
    }
    match command.spawn() {
        // Somebody has to wait for it, or it stays around as long as the game does.
        Ok(mut child) => _ = std::thread::spawn(move || child.wait()),
        Err(e) => eprintln!("Could not show {}: {e}", path.display()),
    }
}
