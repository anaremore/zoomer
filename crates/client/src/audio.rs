//! Sound. Listens for [`GameEvent`] and reads `Game` and `Settings`.
//!
//! The game only describes what is going on, once per frame. The synths and the
//! mixer run in the audio callback, and music is decoded on a thread of its own.

mod ambience;
mod beat;
mod dsp;
mod engine;
mod garage;
mod horn;
mod mixer;
mod music;
mod output;
mod players;
pub mod shots;
pub mod shows;
#[cfg(test)]
mod tests;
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
use dsp::Noise;
use mixer::{Command, Drive, State, Volumes};
use music::Folder;
use output::{Link, Mode};
use players::Other;
use shots::Shot;
use traffic::Near;
pub use voices::Packet;
use voices::{Place, Speaker};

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
#[allow(dead_code)] // Not every course is there yet.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Venue {
    #[default]
    Coast,
    City,
    Drift,
    Street,
    Beach,
    Putt,
    PuttEvening,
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

#[derive(Resource)]
struct Sound {
    /// Missing in automated runs, which stay silent.
    link: Option<SyncCell<Link>>,
    rng: Noise,
    folder: Option<Folder>,
    count: Option<u32>,
    /// Seconds until each kind of contact may be heard again.
    rest: [f32; 5],
    /// Seconds until a flat tire slaps the road again, and whether the engine and the gears
    /// were failing a moment ago.
    flap: f32,
    failing: (bool, bool),
    /// Meters walked since the last footstep, and seconds since the last turn of a spanner.
    walked: f32,
    turned: f32,
    /// Seconds until the ice cream van may chime again.
    chime: f32,
    boosting: bool,
    /// Falls away after finishing, when the rules stop the car dead.
    coasting: f32,
}

pub fn plugin(app: &mut App) {
    let args: Vec<String> = std::env::args().collect();
    // `--audio-wav <file>` writes the sound to a file instead of playing it.
    let mode = if let Some(i) = args.iter().position(|a| a == "--audio-wav") {
        args.get(i + 1).map(|path| Mode::Capture(path.into()))
    } else if args.iter().any(|a| ["--screenshots", "--along", "--menu-shots", "--net-create", "--net-join"].contains(&a.as_str())) {
        None
    } else {
        Some(Mode::Speakers)
    };
    let beat = beat::Shared::default();
    let (link, ear) = mode.and_then(|mode| output::start(mode, beat.clone())).unzip();
    app.insert_resource(Ears { voices: ear.map(|e| Arc::new(Mutex::new(e))), beat });
    app.add_message::<GameEvent>()
        .add_message::<UiSound>()
        .add_message::<Play>()
        .init_resource::<Venue>()
        .insert_resource(Sound {
            link: link.map(SyncCell::new),
            rng: Noise::new(std::process::id()),
            folder: None,
            count: None,
            rest: [0.0; 5],
            flap: 0.0,
            failing: (false, false),
            walked: 0.0,
            turned: 0.0,
            chime: 0.0,
            boosting: false,
            coasting: 0.0,
        })
        .add_systems(PostUpdate, (describe, one_shots).chain());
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
    venue: Res<Venue>,
    voice: Res<Voice>,
    time: Res<Time<Real>>,
    mut sound: ResMut<Sound>,
) {
    let sound = &mut *sound;
    let Some(link) = sound.link.as_mut().map(SyncCell::get) else { return };
    link.play_on(&settings.speakers);
    let w = &game.world;
    let playing = *screen.get() == Screen::Playing;
    let done = w.phase == Phase::Done;

    let folder = match screen.get() {
        Screen::MainMenu | Screen::Setup | Screen::Driver | Screen::Shop | Screen::Records | Screen::Lobby => Folder::Menu,
        // Settings can be opened from anywhere, so leave the music be.
        Screen::Settings => sound.folder.unwrap_or(Folder::Menu),
        // Ends just before the track does, or it would start over.
        Screen::Playing if game.finale.is_some_and(|f| f.age < f.length() + 2.5) => Folder::Finish,
        Screen::Playing if done || session.status == Status::Results => Folder::Results,
        Screen::Playing => match *venue {
            Venue::Coast => Folder::Coast,
            Venue::City => Folder::City,
            Venue::Drift => Folder::Drift,
            Venue::Street => Folder::Street,
            Venue::Beach => Folder::Beach,
            Venue::Putt => Folder::Putt,
            Venue::PuttEvening => Folder::PuttEvening,
        },
    };
    if sound.folder != Some(folder) {
        sound.folder = Some(folder);
        link.play_from(folder);
    }

    let pedals = if game.bot { sim::bot::drive(w) } else { controls.drive };
    sound.coasting =
        if done { sound.coasting * (-1.2 * time.delta_secs()).exp() } else { w.car.speed };
    let drive = Drive {
        car: w.car.kind,
        bought: settings.worn().wear.horn(),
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
        away: w.foot.is_some(),
        rain: if w.weather == sim::Weather::Rain { crate::rain::heard(w) } else { 0.0 },
    };
    link.send(Command::State(State {
        drive,
        near: nearest(w),
        others: others(w, &session, sound.coasting),
        speakers: speakers(w, &session, &voice, sound.coasting),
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
        muffled: game.paused || (!playing && folder != Folder::Menu),
    }));
}

/// The other players, as heard from this car.
fn others(w: &sim::World, session: &Session, speed: f32) -> [Option<Other>; players::OTHERS] {
    std::array::from_fn(|i| {
        let r = session.remotes.get(i)?;
        let player = session.room.iter().flat_map(|room| &room.players).find(|p| p.id == r.id);
        Some(Other {
            id: r.id,
            car: r.kind,
            bought: player.map_or(0, |p| p.wear.horn()),
            speed: r.car_speed,
            boosting: r.boosting,
            crashed: r.crashed,
            horn: r.horn,
            siren: r.siren,
            dx: r.car.x - w.car.x,
            ds: r.car.s - w.car.s,
            closing: speed - r.car_speed,
        })
    })
}

/// Everyone else in the room, and where their voices come from.
fn speakers(w: &sim::World, session: &Session, voice: &Voice, speed: f32) -> [Option<Speaker>; players::OTHERS] {
    let Some(room) = &session.room else { return default() };
    let nearby = session.status == Status::Playing && room.hear == protocol::Hear::Nearby;
    let mut others = room.players.iter().filter(|p| p.id != room.you);
    std::array::from_fn(|_| {
        let id = others.next()?.id;
        let gain = voice.gain(id);
        if !nearby {
            return Some(Speaker { id, gain, place: None });
        }
        let r = session.remotes.iter().find(|r| r.id == id);
        let place = r.map(|r| Place {
            dx: r.car.x - w.car.x,
            ds: r.car.s - w.car.s,
            closing: speed - r.car_speed,
        });
        // Whoever can't be seen for the moment is far away.
        Some(Speaker { id, gain: if place.is_some() { gain } else { 0.0 }, place })
    })
}

/// The closest vehicles, nearest first.
fn nearest(w: &sim::World) -> [Option<Near>; traffic::VOICES] {
    let mut near = [None; traffic::VOICES];
    for (i, v) in w.traffic.vehicles.iter().enumerate() {
        // Wrecks have stopped making noise.
        if w.loose_at(i).is_some_and(|l| l.wrecked.is_some()) {
            continue;
        }
        let Some(body) = w.vehicle(i) else { continue };
        let ds = body.s - w.car.s;
        if ds.abs() > traffic::REACH {
            continue;
        }
        let size = match v.kind {
            Kind::Car | Kind::Taxi | Kind::Own(_) | Kind::Legend(_) => 0.0,
            Kind::Van => 0.4,
            Kind::Truck => 1.0,
        };
        // The nearest part of a long truck is what is heard.
        let ds = ds - ds.clamp(-1.0, 1.0) * v.kind.size().2.min(ds.abs()) * 0.5;
        let closing = w.car.velocity_s() - body.vs;
        let mut next = Some(Near { id: i as u32, size, dx: body.x - w.car.x, ds, closing });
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
) {
    let Sound { link, rng, count, rest, chime, boosting, walked, turned, flap, failing, .. } = &mut *sound;
    let Some(link) = link.as_mut().map(SyncCell::get) else {
        events.clear();
        clicks.clear();
        extra.clear();
        return;
    };
    let mut play = |shot: Shot| link.send(Command::Shot(shot));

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
        if foot.act != sim::Act::Free || foot.y > 0.0 {
            *walked = 0.0;
        } else if *walked > crate::people::walk::step_length(foot.pace()) {
            *walked = 0.0;
            play(shots::step(foot.pace() > 6.0).vary(rng, 0.12));
        }
        *turned += dt;
        if foot.fixing && *turned > 0.21 {
            *turned = 0.0;
            play(shots::spanner().vary(rng, 0.06));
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
        if !heard {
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
            Event::StyleStroke => play(shots::style_stroke()),
            Event::Drift(..) | Event::WallPass(..) => play(shots::style_stroke()),
            Event::TooFast | Event::GaveUp(_) | Event::BallLost => play(shots::too_fast()),
            Event::Holed | Event::Sunk(..) => shots::holed().into_iter().for_each(&mut play),
            Event::NextHole(_) => {}
            Event::Finished | Event::RoundOver => shots::finished().into_iter().for_each(&mut play),
            // Scraping is a continuous sound, driven by `Game::scraping`.
            Event::GotOut(_) | Event::Refused => play(shots::door(false).vary(rng, 0.05)),
            Event::GotIn => play(shots::door(true).vary(rng, 0.05)),
            Event::Evicted(vehicle) => {
                let Some((side, faint)) = place(vehicle) else { continue };
                play(shots::door(false).vary(rng, 0.05).placed(side, faint));
                play(shots::thrown(9.0).vary(rng, 0.15).placed(side, faint * 0.7));
            }
            Event::Thrown(speed) => play(shots::thrown(speed).vary(rng, 0.08)),
            Event::Died => play(shots::thrown(24.0).vary(rng, 0.05)),
            Event::CameBack => play(shots::door(true).vary(rng, 0.05)),
            Event::Jumped | Event::Hopped(_) => play(shots::hop().vary(rng, 0.08)),
            Event::Honk(vehicle) if ready(4) => {
                let Some((side, faint)) = place(vehicle) else { continue };
                let size = match w.traffic.vehicles[vehicle as usize].kind {
                    Kind::Truck => 1.0,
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
