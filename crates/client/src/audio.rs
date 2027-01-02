//! Sound. Listens for [`GameEvent`] and reads `Game` and `Settings`.
//!
//! The game only describes what is going on, once per frame. The synths and the
//! mixer run in the audio callback, and music is decoded on a thread of its own.

mod ambience;
mod around;
mod beat;
mod caddie;
pub mod casino;
mod dsp;
mod engine;
pub mod garage;
mod green;
mod horn;
mod mixer;
mod music;
mod output;
mod players;
mod putt;
pub mod shots;
pub mod shows;
pub mod tape;
mod traffic;
pub mod voices;
mod wav;

use std::sync::{Arc, Mutex};

use bevy::{platform::cell::SyncCell, prelude::*};
use rtrb::Producer;
use sim::{CarKind, Event, Kind, Phase};

use crate::{
    Game, input,
    net::{Session, Status},
    settings::{Screen, Settings},
    signals::Signals,
    voice::Voice,
};
pub use dsp::Noise;
use mixer::{Command, Drive, State, Volumes};
pub use music::Cue;
use music::Folder;
use output::{Link, Mode};
pub use output::{FILM_RATE, Take};
use shots::Shot;
use traffic::Near;
pub use caddie::gladness;
pub use around::{hidden, hushed, who_hears};
pub use voices::{Packet, VoiceEffects, opens, playing, said};

/// Every rule event, forwarded once per occurrence.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct GameEvent(pub sim::Event);

/// Write one of these to make the interface heard. Works while paused.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiSound {
    Move,
    Confirm,
    Back,
}

/// Which music a course gets. Set this when loading a course.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Venue {
    #[default]
    Coast,
    Drift,
    Street,
    Beach,
    Putt,
    PuttEvening,
    Quarry,
    Dirt,
    Motocross,
    Studio,
    Hill,
    Airport,
    CutUpCoast,
    CutUpCity,
    CutUpCanyon,
    CutUpMountain,
    CutUpRough,
    Mall,
    Casino,
}

/// Something in the casino for which the music of the place makes room. Set by whoever knows when.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Interlude {
    #[default]
    None,
    /// The player digs in the sand.
    Bunker,
    /// Somebody in the room has won big.
    Jackpot,
}

/// Where voices from the network go. Only the thread that receives them uses it.
pub type Ear = Arc<Mutex<Producer<Packet>>>;

/// Voices are missing when nothing plays any sound.
#[derive(Resource, Clone, Default)]
pub struct Ears {
    pub voices: Option<Ear>,
    /// What the music is doing.
    pub beat: beat::Shared,
}

/// A sound of something that belongs to nobody's rules. See `epic`.
#[derive(Message, Clone, Copy, Debug)]
pub struct Play(pub Shot);

/// Where the sound of a film is made. Empty unless there is one.
#[derive(Resource)]
pub struct FilmTape(pub Option<std::sync::mpsc::SyncSender<Take>>);

#[derive(Resource)]
struct Sound {
    /// Missing in automated runs, which stay silent.
    link: Option<SyncCell<Link>>,
    rng: Noise,
    folder: Option<Folder>,
    /// Which song everybody hears, if the DJ has a say in it, and none while he is quiet.
    song: Option<Option<u8>>,
    count: Option<u32>,
    /// Seconds until each kind of contact may be heard again.
    rest: [f32; 5],
    /// Seconds until a flat tire slaps the road again, and whether the engine and the gears
    /// were failing a moment ago.
    flap: f32,
    failing: (bool, bool),
    /// Meters walked since the last footstep, and seconds since the last turn of a spanner.
    walked: f32,
    /// Seconds until the ice cream van may chime again.
    chime: f32,
    boosting: bool,
    /// Falls away after finishing, when the rules stop the car dead.
    coasting: f32,
    /// All that goes on for longer at Putt Palace: see `caddie`.
    green: green::Green,
    /// Seconds until one of the regulars in the casino pulls a lever.
    regulars: f32,
}

pub fn plugin(app: &mut App) {
    let args: Vec<String> = std::env::args().collect();
    // `--audio-wav <file>` writes the sound to a file instead of playing it.
    let mut tape = None;
    let mode = if let Some(i) = args.iter().position(|a| a == "--audio-wav") {
        args.get(i + 1).map(|path| Mode::Capture(path.into()))
    } else if args.iter().any(|a| a == "--film") {
        // It waits for the sound of every picture, so nothing comes late.
        let (send, takes) = std::sync::mpsc::sync_channel(0);
        tape = Some(send);
        Some(Mode::Film(takes))
    } else if args.iter().any(|a| ["--offscreen", "--screenshots", "--postcards", "--along", "--menu-shots", "--clips", "--net-create", "--net-join", "--net-alone"].contains(&a.as_str())) {
        None
    } else {
        Some(Mode::Speakers)
    };
    let beat = beat::Shared::default();
    let (link, ear) = mode.and_then(|mode| output::start(mode, beat.clone())).unzip();
    app.insert_resource(Ears { voices: ear.map(|e| Arc::new(Mutex::new(e))), beat });
    app.insert_resource(FilmTape(tape));
    app.add_message::<GameEvent>()
        .add_message::<UiSound>()
        .add_message::<Play>()
        .init_resource::<Venue>()
        .init_resource::<Interlude>()
        .init_resource::<tape::Tape>()
        .insert_resource(Sound {
            link: link.map(SyncCell::new),
            rng: Noise::new(std::process::id()),
            folder: None,
            song: None,
            count: None,
            rest: [0.0; 5],
            flap: 0.0,
            failing: (false, false),
            walked: 0.0,
            chime: 0.0,
            boosting: false,
            coasting: 0.0,
            green: default(),
            regulars: 0.0,
        })
        .add_systems(PostUpdate, (attend, describe, one_shots).chain());
}

/// Has the caddie listen, on the one course that has one.
fn attend(
    (game, session, card): (Res<Game>, Res<Session>, Res<crate::card::Up>),
    time: Res<Time<Real>>,
    screen: Res<bevy::prelude::State<Screen>>,
    eye: Query<&Transform, With<crate::scene::Eye>>,
    mut events: MessageReader<GameEvent>,
    mut wonders: MessageReader<crate::palace::Wonder>,
    mut play: MessageWriter<Play>,
    mut sound: ResMut<Sound>,
    mut caddie: Local<caddie::Caddie>,
) {
    let w = &game.world;
    if w.is_meet() && *screen.get() == Screen::Playing && !game.paused {
        let right = eye.iter().next().map_or(Vec3::X, |t| t.right().as_vec3());
        let ear = w.foot.map_or((w.car.x, w.car.s), |f| (f.x, f.s));
        let Sound { rng, green, regulars, .. } = &mut *sound;
        let (murmur, shot) = casino::around(w.road, ear, (right.x, -right.z), regulars, time.delta_secs().min(0.05), rng);
        *green = green::Green { murmur, ..default() };
        play.write_batch(shot.into_iter().map(Play));
        events.clear();
        wonders.clear();
        return;
    }
    if w.putt.is_none() || *screen.get() != Screen::Playing {
        events.clear();
        wonders.clear();
        caddie.rest();
        sound.green = default();
        return;
    }
    if game.paused {
        return;
    }
    let right = eye.iter().next().map_or(Vec3::X, |t| t.right().as_vec3());
    let right = Vec2::new(right.x, -right.z).normalize_or(Vec2::X);
    // With whomever we watch.
    let watched = game.spectates.and_then(|id| session.remotes.iter().find(|r| r.id == id));
    let at = watched.map_or((w.car.x, w.car.s), |r| (r.car.x, r.car.s));
    let cars: Vec<_> = session.remotes.iter().filter(|r| r.foot.is_none()).map(|r| (r.id, r.car)).collect();
    let won = session.played().filter(|_| session.status == Status::Results).map(|room| {
        let first = room.ranking().first().map(|p| p.id);
        first == Some(room.you)
    });
    let scene = caddie::Scene { world: w, cars: &cars, ear: at, right: right.into(), tide: crate::palace::tide(w), card: card.0, won, dt: time.delta_secs().min(0.05) };
    let events: Vec<Event> = events.read().map(|e| e.0).collect();
    let wonders: Vec<_> = wonders.read().copied().collect();
    let mut shots = Vec::new();
    let Sound { rng, green, .. } = &mut *sound;
    *green = caddie.listen(&scene, &events, &wonders, rng, &mut shots);
    play.write_batch(shots.into_iter().map(Play));
}

/// Tells the mixer what the world sounds like right now.
fn describe(
    game: Res<Game>,
    controls: Res<input::Controls>,
    settings: Res<Settings>,
    screen: Res<bevy::prelude::State<Screen>>,
    session: Res<Session>,
    signals: Res<Signals>,
    menu: Res<crate::menu::Menu>,
    temper: Res<crate::rough::crew::Temper>,
    (venue, interlude, dj): (Res<Venue>, Res<Interlude>, Res<crate::lot::dj::Dj>),
    (voice, bass, emotes): (Res<Voice>, Res<crate::bass::Bass>, Res<crate::emotes::Emotes>),
    eye: Query<&Transform, With<crate::scene::Eye>>,
    time: Res<Time<Real>>,
    mut sound: ResMut<Sound>,
    mut tape: ResMut<tape::Tape>,
) {
    let sound = &mut *sound;
    let mut link = sound.link.as_mut().map(SyncCell::get);
    if let Some(link) = &mut link {
        link.play_on(&settings.speakers);
    }
    let w = &game.world;
    let playing = *screen.get() == Screen::Playing;
    let done = w.phase == Phase::Done;

    let course = match *venue {
        Venue::Coast => Folder::Coast,
        Venue::Drift => Folder::Drift,
        Venue::Street => Folder::Street,
        Venue::Beach => Folder::Beach,
        Venue::Putt => Folder::Putt,
        Venue::PuttEvening => Folder::PuttEvening,
        Venue::Quarry => Folder::Quarry,
        Venue::Dirt => Folder::Dirt,
        Venue::Motocross => Folder::Motocross,
        Venue::Studio => Folder::Studio,
        Venue::Hill => Folder::Hill,
        Venue::Airport => Folder::Airport,
        Venue::CutUpCoast => Folder::CutUpCoast,
        Venue::CutUpCity => Folder::CutUpCity,
        Venue::CutUpCanyon => Folder::CutUpCanyon,
        Venue::CutUpMountain => Folder::CutUpMountain,
        Venue::CutUpRough => Folder::CutUpRough,
        Venue::Mall => Folder::Mall,
        Venue::Casino => Folder::Casino,
    };
    let podium = session.status == Status::Results && session.card.as_ref().is_some_and(|r| r.is_ceremony());
    let folder = match screen.get() {
        // Ends just before the track does, or it would start over.
        Screen::Playing if game.finale.is_some_and(|f| f.age < f.length() + 2.5) => Folder::Finish,
        _ if podium => Folder::PartyWinner,
        _ if session.status == Status::Between => Folder::Party,
        Screen::MainMenu | Screen::Setup | Screen::Driver | Screen::Shop | Screen::Records | Screen::Lobby => Folder::Menu,
        // Settings can be opened from anywhere, so leave the music be.
        Screen::Settings => sound.folder.unwrap_or(Folder::Menu),
        Screen::Playing if done || session.status == Status::Results => Folder::Results,
        Screen::Playing if w.chase.is_some() => Folder::Getaway,
        Screen::Playing => match *interlude {
            Interlude::None => course,
            Interlude::Bunker => Folder::Bunker,
            Interlude::Jackpot => Folder::Jackpot,
        },
    };
    let cue = crate::lot::dj::cue(&game, &session, &dj).filter(|_| folder == Folder::Mall);
    let song = cue.map(|c| c.song);
    // At the mall somebody will say in a moment which one it is.
    if (sound.folder, sound.song) != (Some(folder), song) && (folder != Folder::Mall || cue.is_some()) {
        (sound.folder, sound.song) = (Some(folder), song);
        if let Some(link) = &mut link {
            link.play_from(folder, course, cue);
        }
    }

    let pedals = if game.bot && w.putt.is_none() { game.thought } else { controls.drive };
    sound.coasting =
        if game.onlooker { w.car.speed } else if done { sound.coasting * (-1.2 * time.delta_secs()).exp() } else { w.car.speed };
    let drive = Drive {
        car: w.car.kind,
        bought: settings.worn(w.own_kind()).wear.horn(),
        speed: sound.coasting,
        throttle: if done || w.disabled() || w.car.misfiring { 0.0 } else { pedals.throttle },
        brake: pedals.brake,
        boosting: w.car.boosting && !done,
        neutral: done || w.crashed > 0.0 || w.disabled() || matches!(w.phase, Phase::Ready(_)),
        crashed: w.crashed > 0.0,
        grip_used: if done { 0.0 } else { w.car.grip_used },
        scrape: if done { 0.0 } else { game.scraping },
        horn: signals.horn,
        siren: signals.siren,
        away: w.foot.is_some() || game.onlooker,
        coasts: w.road.coasts() && !game.backdrop,
        rain: if w.weather == sim::Weather::Rain { crate::rain::heard(w) } else { 0.0 },
    };
    let ear = around::Ear::new(&game, &session, eye.iter().next().map_or(Vec3::X, |t| t.right().as_vec3()));
    let state = State {
        drive,
        near: nearest(w, around::hidden(&game).and_then(|id| session.remotes.iter().find(|r| r.id == id))),
        others: ear.others(&game, &session),
        speakers: ear.speakers(&game, &session, &voice, &emotes),
        voice_effects: settings.voice_effects,
        volumes: Volumes {
            master: settings.master,
            music: settings.music,
            engine: settings.engine,
            sfx: settings.sfx,
            voice: settings.voice_volume,
        },
        world: playing && !game.paused,
        sea: !game.paused,
        angry: temper.honking(),
        tried: menu.tried_horn(),
        muffled: game.paused || (!playing && !matches!(folder, Folder::Menu | Folder::Party | Folder::PartyWinner)),
        green: sound.green,
        bass: bass.loud,
    };
    tape.hear(&state);
    if let Some(link) = link {
        link.send(Command::State(state));
    }
}

/// The closest vehicles, nearest first. A robber who hides sounds like all the others.
fn nearest(w: &sim::World, hidden: Option<&crate::net::Remote>) -> [Option<Near>; traffic::VOICES] {
    let mut near = [None; traffic::VOICES];
    for (i, v) in w.traffic.vehicles.iter().enumerate() {
        // Wrecks have stopped making noise.
        if w.loose_at(i).is_some_and(|l| l.wrecked.is_some()) {
            continue;
        }
        let hides = hidden.filter(|r| r.ride == i as u32 && r.foot.is_none() && !r.crashed);
        let Some((x, s, vs)) = w.vehicle(i).map(|b| (b.x, b.s, b.vs)).or(hides.map(|r| (r.car.x, r.car.s, r.velocity.1))) else { continue };
        let ds = s - w.car.s;
        if ds.abs() > traffic::REACH {
            continue;
        }
        let size = match v.kind {
            Kind::Car | Kind::Taxi | Kind::Own(_) | Kind::Legend(_) => 0.0,
            Kind::Van => 0.4,
            Kind::Truck | Kind::Dumper => 1.0,
        };
        // The nearest part of a long truck is what is heard.
        let ds = ds - ds.clamp(-1.0, 1.0) * v.kind.size().2.min(ds.abs()) * 0.5;
        let closing = w.car.velocity_s() - vs;
        let mut next = Some(Near { id: i as u32, size, dx: x - w.car.x, ds, closing });
        for slot in &mut near {
            let farther = |a: &Option<Near>, b: &Option<Near>| match (a, b) {
                (Some(a), Some(b)) => a.ds.abs() > b.ds.abs(),
                (None, Some(_)) => true,
                _ => false,
            };
            if farther(slot, &next) {
                std::mem::swap(slot, &mut next);
            }
        }
    }
    near
}

fn one_shots(
    game: Res<Game>,
    time: Res<Time<Real>>,
    screen: Res<bevy::prelude::State<Screen>>,
    mut events: MessageReader<GameEvent>,
    mut clicks: MessageReader<UiSound>,
    mut extra: MessageReader<Play>,
    mut sound: ResMut<Sound>,
    mut tape: ResMut<tape::Tape>,
) {
    let Sound { link, rng, count, rest, chime, boosting, walked, flap, failing, .. } = &mut *sound;
    let mut link = link.as_mut().map(SyncCell::get);
    let mut play = |shot: Shot| {
        tape.strike(shot);
        if let Some(link) = &mut link {
            link.send(Command::Shot(shot));
        }
    };

    for click in clicks.read() {
        play(match click {
            UiSound::Move => shots::ui_move().vary(rng, 0.03),
            UiSound::Confirm => shots::ui_confirm(),
            UiSound::Back => shots::ui_back(),
        });
    }

    for &Play(shot) in extra.read() {
        play(shot);
    }

    let heard = *screen.get() == Screen::Playing && !game.paused;
    let w = &game.world;
    for seconds in rest.iter_mut() {
        *seconds -= time.delta_secs();
    }
    let mut ready = |kind: usize| {
        let ok = rest[kind] <= 0.0;
        if ok {
            rest[kind] = 0.08;
        }
        ok
    };
    let heft = garage::tune(w.car.kind).heft;
    // The ball can be a long way off.
    let away = (w.ball.pos.s - w.car.s).abs();
    let side = (w.ball.pos.x - w.car.x) / (3.0 + away * 0.3);
    let faint = 1.0 / (1.0 + away / 45.0);

    if let Some(foot) = w.foot.filter(|_| heard) {
        let dt = time.delta_secs().min(0.05);
        *walked += foot.pace() * dt;
        if foot.act != sim::Act::Free || foot.y > w.ground(foot.x, foot.s) + 0.05 {
            *walked = 0.0;
        } else if *walked > crate::people::walk::step_length(foot.pace()) {
            *walked = 0.0;
            play(shots::step(foot.pace() > 6.0).vary(rng, 0.12));
        }
    }
    if heard && w.foot.is_none() {
        let speed = w.car.speed.abs();
        let flats = sim::Part::TIRES.iter().filter(|p| w.car.damage.step(**p) == 2).count();
        *flap -= time.delta_secs();
        if flats > 0 && speed > 3.0 && *flap <= 0.0 {
            // Once a turn, and no faster than can be told apart.
            *flap = (2.1 / speed / flats as f32).max(0.09);
            play(shots::flap().vary(rng, 0.12));
        }
        let now = (w.car.misfiring, w.car.slipping);
        if now.0 && !failing.0 {
            play(shots::backfire().vary(rng, 0.12));
        }
        if now.1 && !failing.1 {
            play(shots::grind().vary(rng, 0.10));
        }
        *failing = now;
    }
    // Where a vehicle is heard: to the side, and how loud.
    let place = |vehicle: u32| {
        w.vehicle(vehicle as usize).map(|b| {
            let away = (b.s - w.car.s).abs();
            ((b.x - w.car.x) / (3.0 + away * 0.3), 1.0 / (1.0 + away / 30.0))
        })
    };

    for &GameEvent(event) in events.read() {
        if !heard || w.putt.is_some() && caddie::takes(&event) {
            continue;
        }
        match event {
            Event::Hit(speed) | Event::HitOther(speed) => play(shots::ball_hit(speed, heft).vary(rng, 0.035)),
            Event::BallTraffic(force) if ready(0) => {
                play(shots::ball_traffic(force).vary(rng, 0.10).placed(side, faint));
            }
            Event::BallBarrier if ready(1) => {
                play(shots::ball_barrier().vary(rng, 0.10).placed(side, faint));
            }
            Event::Bump(strength) if ready(2) => play(shots::bump(strength, heft).vary(rng, 0.10)),
            Event::Shoved(strength) if ready(2) => play(shots::bump(strength * 1.5, heft).vary(rng, 0.10)),
            Event::Rammed(speed) => play(shots::rammed(speed, heft).vary(rng, 0.08)),
            Event::Pileup(vehicle, force) if ready(3) => {
                let Some(at) = w.vehicle(vehicle as usize) else { continue };
                let away = (at.s - w.car.s).abs();
                let faint = 1.0 / (1.0 + away / 30.0);
                let side = (at.x - w.car.x) / (3.0 + away * 0.3);
                play(shots::rammed(force, 0.8).vary(rng, 0.08).placed(side, faint * 0.8));
                if force > 11.0 {
                    let big = w.traffic.vehicles[vehicle as usize].kind.size().1 > 2.0;
                    let size = if big { 0.7 } else { 0.0 };
                    play(shots::tumble(0.5, size).vary(rng, 0.12).placed(side, faint));
                }
            }
            // The crash that comes with it is loud enough.
            Event::FellIn => {}
            Event::Crash => play(shots::crash().vary(rng, 0.05)),
            Event::NearMiss(gap, _) => play(shots::near_miss(w.combo, gap).vary(rng, 0.004)),
            // A near miss at the same moment is the louder of the two.
            Event::CutUp(..) => play(shots::near_miss(w.combo, 1.0).vary(rng, 0.004)),
            Event::Threaded(_) | Event::Together(_) => play(shots::near_miss(w.combo, 0.3).vary(rng, 0.004)),
            // The bump itself is loud enough.
            Event::Touched(_) => {}
            Event::Overtook(_) => play(shots::near_miss(w.combo, 2.0).vary(rng, 0.004).placed(0.0, 0.45)),
            // The fanfare is for strokes, for what is unlocked, for the best places, and for tricks on a bike.
            Event::StyleStroke | Event::Trick(..) => play(shots::style_stroke()),
            Event::Drift(..) | Event::Flew(..) | Event::Stunt(..) => play(shots::near_miss(w.combo, 1.0).vary(rng, 0.004)),
            // The drift along the wall is heard when it ends.
            Event::WallPass(..) => {}
            Event::TooFast => play(shots::too_fast()),
            Event::Holed => shots::holed().into_iter().for_each(&mut play),
            Event::Sunk(..) | Event::GaveUp(_) | Event::BallLost | Event::NextHole(_) | Event::RoundOver => {}
            Event::Finished => shots::finished().into_iter().for_each(&mut play),
            // Scraping is a continuous sound, driven by `Game::scraping`.
            // Doors are heard when they are seen to move: see `doors::swing`. The driver flies later, too.
            Event::GotOut(_) | Event::GotIn | Event::Refused | Event::Evicted(_) => {}
            Event::Thrown(speed) => play(shots::thrown(speed).vary(rng, 0.08)),
            Event::Punched(true) => play(shots::thud(11.0).vary(rng, 0.12)),
            Event::Punched(false) => play(shots::swing().vary(rng, 0.12)),
            Event::Floored => play(shots::thud(17.0).vary(rng, 0.08)),
            Event::Died => play(shots::thrown(24.0).vary(rng, 0.05)),
            Event::CameBack => play(shots::door(true).vary(rng, 0.05)),
            Event::Jumped | Event::Hopped(_) => play(shots::hop().vary(rng, 0.08)),
            Event::Honk(vehicle) if ready(4) => {
                let Some((side, faint)) = place(vehicle) else { continue };
                let size = match w.traffic.vehicles[vehicle as usize].kind {
                    Kind::Truck | Kind::Dumper => 1.0,
                    Kind::Van => 0.5,
                    // No two sound alike.
                    _ => (vehicle % 5) as f32 * 0.09,
                };
                play(shots::honk(size, (vehicle ^ w.tick / 97) % 3 == 0).vary(rng, 0.02).placed(side, faint));
            }
            Event::Honk(_) => {}
            Event::Struck(_) => {}
            Event::Broke(part) => {
                let bad = w.car.damage.step(part);
                match part {
                    _ if part.is_panel() && bad < 2 => {}
                    _ if part.is_panel() => play(shots::clatter(bad == 3).vary(rng, 0.06)),
                    _ if part.is_tire() && bad == 2 => play(shots::puncture()),
                    _ => play(shots::snap(bad == 2).vary(rng, 0.05)),
                }
            }
            Event::Mended(_) => play(shots::fitted()),
            Event::Heaved(vehicle, on_its_wheels) => {
                let Some((side, faint)) = place(vehicle) else { continue };
                let mass = w.traffic.vehicles[vehicle as usize].kind.mass();
                play(shots::landing(if on_its_wheels { 0.9 } else { 0.5 }, mass / 1.4).vary(rng, 0.06).placed(side, faint));
                if !on_its_wheels {
                    play(shots::clatter(false).vary(rng, 0.06).placed(side, faint));
                }
            }
            Event::Disabled => play(shots::broken()),
            Event::Repaired => play(shots::repaired()),
            Event::Shoved(_) | Event::Rub(_) => {}
            Event::Scrape | Event::BallTraffic(_) | Event::BallBarrier | Event::Bump(_) | Event::Pileup(..) => {}
        }
    }

    if heard && game.film.struck {
        play(shots::crash().vary(rng, 0.05));
    }

    let now = match w.phase {
        Phase::Ready(left) if left <= sim::COUNTDOWN => Some(left.ceil() as u32),
        _ => None,
    };
    if now != *count {
        if heard && now.is_some_and(|n| n > 0) {
            play(shots::countdown(false));
        } else if heard && count.is_some() && w.phase == Phase::Playing {
            play(shots::countdown(true));
        }
        *count = now;
    }

    *chime -= time.delta_secs();
    let started = w.car.boosting && !*boosting;
    *boosting = w.car.boosting;
    if heard && started && *chime <= 0.0 && w.car.kind == CarKind::IceCream {
        *chime = 10.0;
        shots::chime().into_iter().for_each(&mut play);
    }
}
