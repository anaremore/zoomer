//! Hidden switches that let the bot play a whole match with no one at the
//! keyboard, for testing. The wheel is never opened.
//!
//! - `--net-create`: makes a room, prints its code, and starts once
//!   `--net-players N` (2) are there.
//! - `--net-join CODE`: joins and gets ready. `first` takes the first lobby of the list.
//! - `--net-server ADDRESS`, `--net-name NAME`, `--net-car N`, and `--race`
//!   and `--road N` for the host.
//! - `--net-shots DIR`: saves pictures of the match, then exits.
//! - `--net-talk`: chats, as people would.
//! - `--net-voice`: talks too, with a made up voice. Never opens a microphone.

use bevy::{
    app::AppExit,
    prelude::*,
    render::view::screenshot::save_to_disk,
    time::Real,
};
use sim::{CarKind, Mode, Phase, Road};

use super::{Request, Session, Status};
use crate::{
    Game,
    settings::{MatchSetup, Screen, Settings},
};

const PICTURES: usize = 14;

#[derive(Resource, Default)]
pub struct Auto {
    /// The bot is playing by itself.
    pub on: bool,
    create: bool,
    join: Option<String>,
    server: Option<String>,
    name: Option<String>,
    car: Option<CarKind>,
    players: usize,
    race: bool,
    road: Road,
    weather: sim::Forecast,
    shots: Option<String>,
    talk: bool,
    voice: bool,
}

impl Auto {
    pub fn new(args: &[String]) -> Self {
        let has = |flag: &str| args.iter().any(|a| a == flag);
        let value = |flag: &str| {
            args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned()
        };
        let (create, join) = (has("--net-create"), value("--net-join"));
        Self {
            on: create || join.is_some(),
            create,
            join,
            server: value("--net-server"),
            name: value("--net-name"),
            car: value("--net-car").and_then(|v| v.parse().ok()).map(CarKind::from_index),
            players: value("--net-players").and_then(|v| v.parse().ok()).unwrap_or(2),
            race: has("--race"),
            road: value("--road").and_then(|v| v.parse().ok()).map_or(Road::default(), Road::from_index),
            weather: if has("--rain") { sim::Forecast::Rain } else { default() },
            shots: value("--net-shots"),
            talk: has("--net-talk"),
            voice: has("--net-voice"),
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Auto>().add_systems(Startup, enter).add_systems(
        Update,
        (lobby, talk, pictures).before(super::Receive).run_if(|auto: Res<Auto>| auto.on),
    );
}

fn enter(
    auto: Res<Auto>,
    mut settings: ResMut<Settings>,
    mut requests: MessageWriter<Request>,
    mut screen: ResMut<NextState<Screen>>,
) {
    if auto.on {
        // Where people come from. The menus have a part in starting a match too.
        screen.set(Screen::Lobby);
    }
    if let Some(server) = &auto.server {
        settings.server = server.clone();
    }
    if let Some(name) = &auto.name {
        settings.player_name = name.clone();
    }
    settings.voice = auto.voice;
    if let Some(car) = auto.car {
        settings.car = car;
    }
    if auto.create {
        requests.write(Request::Create);
    } else if let Some(code) = auto.join.as_ref().filter(|code| *code != "first") {
        requests.write(Request::Join(code.clone()));
    }
}

fn lobby(
    auto: Res<Auto>,
    session: Res<Session>,
    mut game: ResMut<Game>,
    mut requests: MessageWriter<Request>,
    mut stage: Local<u8>,
    mut said: Local<Option<String>>,
) {
    if session.error != *said {
        *said = session.error.clone();
        println!("net: {}", session.error.as_deref().unwrap_or("fine"));
    }
    if session.status == Status::Playing {
        // Joined bots set off a little later, or everyone would drive the same line.
        game.bot = auto.create || game.world.clock > 0.5;
        if let Some(actor) = &mut game.actor {
            actor.late = u32::from(!auto.create) * 4;
        }
    }
    let listed = session.listing.lobbies.first().filter(|_| session.room.is_none() && *stage == 0);
    if let Some(lobby) = listed.filter(|_| auto.join.as_ref().is_some_and(|code| code == "first")) {
        println!("net: picks {}", lobby.code);
        requests.write(Request::Join(lobby.code.clone()));
        // Until we are in it.
        *stage = 3;
        return;
    }
    let Some(room) = session.room.as_ref().filter(|_| session.status == Status::Lobby) else {
        return;
    };
    if *stage == 0 || *stage == 3 {
        *stage = 1;
        println!("net: room {}", room.code);
        requests.write(Request::SetReady(true));
        if auto.create {
            let mode = if auto.race { Mode::Race } else { Mode::Golf };
            requests.write(Request::SetSetup(MatchSetup { mode, road: auto.road, seed: 2, density: 1, weather: auto.weather, ..default() }));
        }
    }
    if auto.create
        && *stage == 1
        && room.players.len() >= auto.players
        && room.players.iter().all(|p| p.ready)
    {
        *stage = 2;
        requests.write(Request::Start);
    }
}

/// Says something every few seconds, typed or ready-made.
fn talk(
    auto: Res<Auto>,
    session: Res<Session>,
    time: Res<Time<Real>>,
    mut chat: ResMut<crate::chat::Chat>,
    mut requests: MessageWriter<Request>,
    mut next: Local<(f32, u8)>,
) {
    const LINES: [&str; 4] = [
        "Same rules as last time?",
        "I brought the bus. It does not brake.",
        "Whoever hits the ice cream van buys the ice cream, and I mean a big one",
        "ok ok go",
    ];
    let now = time.elapsed_secs();
    let every = if session.status == Status::Lobby { 1.6 } else { 3.1 };
    if !auto.talk || session.room.is_none() || !session.house.chat || now < next.0 + every {
        return;
    }
    let turn = next.1 as usize;
    *next = (now, next.1.wrapping_add(1));
    // What typing on the road looks like.
    chat.open = session.status == Status::Playing && auto.create && turn % 4 == 3;
    if chat.open {
        chat.text = "nobody touch my bal".into();
        return;
    }
    let say = if session.status == Status::Lobby || turn % 4 == 0 {
        protocol::Say::Text(LINES[(turn + usize::from(auto.create)) % LINES.len()].into())
    } else {
        protocol::Say::Phrase(turn as u8 % protocol::PHRASES.len() as u8)
    };
    requests.write(Request::Say(say));
}

fn pictures(
    mut commands: Commands,
    auto: Res<Auto>,
    canvas: Res<crate::offscreen::Canvas>,
    session: Res<Session>,
    game: Res<Game>,
    time: Res<Time<Real>>,
    mut taken: Local<usize>,
    mut early: Local<usize>,
    mut last: Local<f32>,
    mut done: Local<Option<f32>>,
    mut exit: MessageWriter<AppExit>,
) {
    let now = time.elapsed_secs();
    let results = session.status == Status::Results;
    if results && done.is_none() {
        *done = Some(now);
        for p in session.room.iter().flat_map(|r| &r.players) {
            println!("net: result {} {:?}", p.name, p.result);
        }
    }
    let ended = done.is_some_and(|t| now - t > 1.5);
    if ended && done.is_some_and(|t| now - t > 4.0) {
        exit.write(AppExit::Success);
    }
    let Some(dir) = auto.shots.as_ref().filter(|_| game.actor.is_none()) else { return };
    // Mostly when another car is right ahead or in view.
    let w = &game.world;
    let nearest = session.remotes.iter().map(|r| r.car.s - w.car.s).filter(|&d| d > 2.0);
    let nearest = nearest.fold(f32::MAX, f32::min);
    let playing = session.status == Status::Playing && w.phase == Phase::Playing;
    // The introduction and the countdown, by seconds left until the start.
    const BEFORE: [f32; 5] = [8.5, 6.5, 4.0, 2.5, 0.5];
    let left = (sim::GO_TICK as f32 - w.tick as f32) * sim::DT;
    if session.status == Status::Playing && *early < BEFORE.len() && left <= BEFORE[*early] && left > 0.0 {
        commands
            .spawn(canvas.shot())
            .observe(save_to_disk(format!("{dir}/before-{}.png", *early)));
        *early += 1;
    }
    let every = match nearest {
        ..18.0 => 0.7,
        ..70.0 => 4.0,
        _ => 14.0,
    };
    let due = playing && now - *last > every;
    if (due && *taken < PICTURES) || (ended && *taken < 100) {
        *last = now;
        let name = if ended { "end".into() } else { taken.to_string() };
        println!("net: picture {name} at {:.1} s, next car {nearest:.1} m ahead", w.clock);
        *taken = if ended { 100 } else { *taken + 1 };
        commands
            .spawn(canvas.shot())
            .observe(save_to_disk(format!("{dir}/{name}.png")));
    }
}
