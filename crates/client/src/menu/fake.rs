//! `--fake-lobby`: a pretend server, for building and photographing the lobby.
//! Joining with the code FULL shows an error.

use bevy::prelude::*;
use sim::{CarKind, Mode, Phase};

use super::Menu;
use crate::{
    Game,
    net::{Player, PlayerResult, Request, Room, Said, Session, Status},
    settings::{MatchSetup, Settings},
};

pub fn plugin(app: &mut App) {
    app.init_resource::<Session>().add_message::<Request>().add_systems(PreUpdate, serve);
}

fn player(id: u8, name: &str, ready: bool) -> Player {
    Player { id, name: name.into(), color: id, car: CarKind::from_index(id * 2 + 1), driver: crate::people::cast::look(id as usize), plate: default(), ready, connected: true, result: None }
}

fn result(mode: Mode, time: f32, strokes: u32, style: u32, holed: bool) -> Option<PlayerResult> {
    let (strokes, style_strokes) = if mode == Mode::Golf { (strokes, style) } else { (0, 0) };
    let score = time + (strokes - style_strokes) as f32 * sim::STROKE_SECONDS;
    Some(PlayerResult { time, strokes, style_strokes, score, holed })
}

/// What happens next, and when.
#[derive(Default)]
struct Plan {
    wait: f32,
    join: Option<String>,
}

fn serve(
    mut requests: MessageReader<Request>,
    mut session: ResMut<Session>,
    settings: Res<Settings>,
    game: Res<Game>,
    menu: Res<Menu>,
    time: Res<Time<Real>>,
    mut plan: Local<Plan>,
) {
    let session = &mut *session;
    let say = |session: &mut Session, from: u8, text: &str| {
        let number = session.chat.last().map_or(1, |l| l.number + 1);
        let player = session.room.iter().flat_map(|r| &r.players).find(|p| p.id == from);
        let Some((name, color)) = player.map(|p| (p.name.clone(), p.color)) else { return };
        let at = std::time::Instant::now();
        session.chat.push(Said { number, from, name, color, text: text.into(), phrase: false, at });
    };
    plan.wait -= time.delta_secs();
    for request in requests.read() {
        let you = session.room.as_ref().map_or(0, |r| r.you);
        let me = session.room.as_mut().and_then(|r| r.players.iter_mut().find(|p| p.id == you));
        match request {
            Request::Create | Request::Join(_) => {
                session.status = Status::Connecting;
                session.error = None;
                plan.wait = 1.0;
                plan.join = if let Request::Join(code) = request { Some(code.clone()) } else { None };
            }
            Request::SetReady(ready) => me.into_iter().for_each(|p| p.ready = *ready),
            Request::SetColor(color) => me.into_iter().for_each(|p| p.color = *color),
            Request::SetCar(car) => me.into_iter().for_each(|p| p.car = *car),
            Request::SetSetup(setup) => {
                session.room.iter_mut().for_each(|r| r.setup = *setup);
            }
            Request::Start => {
                session.status = Status::Playing;
                plan.wait = if menu.automated { 5.0 } else { 20.0 };
            }
            Request::Rematch => {
                session.status = Status::Lobby;
                for p in session.room.iter_mut().flat_map(|r| &mut r.players) {
                    p.result = None;
                    p.ready = p.id != you;
                }
            }
            Request::Leave => *session = Session::default(),
            Request::Say(words) => say(session, you, words.text()),
            Request::SetHear(hear) => session.room.iter_mut().for_each(|r| r.hear = *hear),
        }
    }
    match session.status {
        Status::Connecting if plan.wait <= 0.0 => {
            if plan.join.as_deref() == Some("FULL") {
                *session = Session::default();
                session.error = Some("That room is full. Ask your friends for a new code.".into());
                return;
            }
            let you = if plan.join.is_some() { 2 } else { 0 };
            let mut players =
                vec![player(0, "Mika", true), player(1, "Bruno", true), player(2, "Jo", true)];
            players[you as usize].name = settings.player_name.clone();
            players[you as usize].ready = false;
            // The widest name there can be, to see that it fits.
            if you == 0 {
                players[1].name = "WWWWWWWWWWWWWWWW".into();
            } else {
                players.push(Player { connected: false, ..player(3, "WWWWWWWWWWWWWWWW", false) });
            }
            session.room = Some(Room {
                code: plan.join.take().unwrap_or("KTRW".into()),
                you,
                host: 0,
                setup: MatchSetup { seed: 4821, ..default() },
                players,
                hear: default(),
            });
            say(session, if you == 0 { 2 } else { 0 }, "Who brings the snacks?");
            say(session, 1, "I am so ready. This time I will not hit the ice cream van, I promise, whatever it plays.");
            session.ping_ms = 38.0;
            session.status = Status::Lobby;
        }
        Status::Playing if plan.wait <= 0.0 || game.world.phase == Phase::Done => {
            if let Some(room) = &mut session.room {
                let mode = room.setup.mode;
                let results = [
                    result(mode, 81.4, 6, 1, true),
                    result(mode, 74.9, 9, 0, true),
                    result(mode, 120.0, 7, 0, false),
                ];
                for (p, r) in room.players.iter_mut().zip(results) {
                    p.result = r;
                }
            }
            session.status = Status::Results;
        }
        _ => {}
    }
}
