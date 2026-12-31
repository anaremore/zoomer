//! Hidden switches that let the bot play a whole match with no one at the
//! keyboard, for testing. The wheel is never opened.
//!
//! - `--net-create`: makes a room, prints its code, and starts once
//!   `--net-players N` (2) are there.
//! - `--net-join CODE`: joins and gets ready. `first` takes the first lobby of the list.
//! - `--net-server ADDRESS`, `--net-name NAME`, `--net-car N`, and `--race`, `--contact`
//!   `--road N` and `--net-bots N` for the host.
//! - `--party`: the host plays a whole Party Night. Everybody goes on when they can, and picks a rule
//!   when asked. With `--net-shots` it takes pictures of all of it.
//! - `--net-alone`: starts a round of Getaway at home instead, against `--net-bots N` (3). `--net-rounds N` ends it
//!   after so many. `--getaway` makes it Getaway for the host of a lobby.
//! - `--drive`: for somebody at the keyboard, and not hidden. Goes straight into a race against bots at home, on `--road N`.
//! - `--net-shots DIR`: saves pictures of the match, then exits.
//! - `--net-film "ROUND FROM TO"`: 24 pictures a second there of that round of Getaway, from one second to another, for a video.
//! - `--net-tip SECOND`: turns its own car over then, to see how that looks to the others. See `tumbling`.
//! - `--net-talk`: chats, as people would.
//! - `--net-orders`: does what it reads from standard input, a line at a time, and prints
//!   what it knows of friends whenever that changes. See `obey`. With `--player DIR`.
//! - `--net-emotes "WAIT NAME ..."`: does these one after the other, with so many seconds in
//!   between, and says so. As they are called in the settings file.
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
    emotes::{self, Choice, Emotes},
    settings::{MatchSetup, Screen, Settings},
};

const PICTURES: usize = 14;

#[derive(Resource, Default)]
pub struct Auto {
    /// The bot is playing by itself.
    pub on: bool,
    /// Somebody plays, but goes straight into the race.
    drive: bool,
    create: bool,
    join: Option<String>,
    server: Option<String>,
    name: Option<String>,
    car: Option<CarKind>,
    players: usize,
    race: bool,
    party: bool,
    getaway: bool,
    alone: bool,
    rounds: u8,
    road: Road,
    weather: sim::Forecast,
    contact: bool,
    bots: u8,
    shots: Option<String>,
    film: Option<(u8, f32, f32)>,
    tip: f32,
    talk: bool,
    voice: bool,
    emotes: Vec<crate::emotes::Choice>,
    pause: f32,
    /// A clip of it is made at the end, and that says when to go.
    clips: bool,
    orders: Option<std::sync::Mutex<std::sync::mpsc::Receiver<String>>>,
}

/// Lines from standard input, without waiting for them.
fn listen() -> std::sync::mpsc::Receiver<String> {
    let (tell, lines) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if tell.send(line).is_err() {
                break;
            }
        }
    });
    lines
}

impl Auto {
    pub fn new(args: &[String]) -> Self {
        let has = |flag: &str| args.iter().any(|a| a == flag);
        let value = |flag: &str| {
            args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned()
        };
        let (create, join, alone) = (has("--net-create"), value("--net-join"), has("--net-alone"));
        let road = value("--road").and_then(|v| v.parse().ok()).map_or(Road::default(), Road::from_index);
        Self {
            on: create || alone || join.is_some() || has("--net-orders"),
            drive: has("--drive"),
            create,
            join,
            server: value("--net-server"),
            name: value("--net-name"),
            car: value("--net-car").and_then(|v| v.parse().ok()).map(CarKind::from_index),
            players: value("--net-players").and_then(|v| v.parse().ok()).unwrap_or(2),
            race: has("--race"),
            party: has("--party"),
            // Alone there are only two kinds of match, and the hill is a road of its own.
            getaway: alone && !matches!(road, Road::Downhill | Road::DivotDowns) || has("--getaway"),
            alone,
            rounds: value("--net-rounds").and_then(|v| v.parse().ok()).unwrap_or(u8::MAX),
            road,
            weather: if has("--rain") { sim::Forecast::Rain } else { default() },
            contact: has("--contact"),
            bots: value("--net-bots").and_then(|v| v.parse().ok()).unwrap_or(if alone { 3 } else { 0 }),
            shots: value("--net-shots"),
            film: value("--net-film").and_then(|v| {
                let mut parts = v.split_whitespace().filter_map(|n| n.parse::<f32>().ok());
                Some((parts.next()? as u8, parts.next()?, parts.next()?))
            }),
            tip: value("--net-tip").and_then(|v| v.parse().ok()).unwrap_or(f32::MAX),
            talk: has("--net-talk"),
            voice: has("--net-voice"),
            emotes: value("--net-emotes").iter().flat_map(|v| v.split_whitespace()).filter_map(crate::emotes::Choice::from_text).collect(),
            pause: value("--net-emotes").and_then(|v| v.split_whitespace().next()?.parse().ok()).unwrap_or(5.0),
            clips: has("--clips"),
            orders: has("--net-orders").then(|| listen().into()),
        }
    }

    /// What the host plays.
    fn setup(&self) -> MatchSetup {
        let mode = if self.race || self.getaway { Mode::Race } else { Mode::Golf };
        let contact = self.contact || self.road.contact();
        let evening = if self.party { protocol::Evening::Whole } else { default() };
        MatchSetup { mode, road: self.road, seed: 2, density: 1, weather: self.weather, contact, chase: self.getaway, evening, ..default() }.tidy()
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Auto>().add_systems(Startup, enter).add_systems(
        Update,
        (lobby, night, talk, obey, emote, faces, runs, raids).before(super::Receive).run_if(|auto: Res<Auto>| auto.on),
    )
    .add_systems(Update, set_off.before(super::Receive).run_if(|auto: Res<Auto>| auto.drive))
    .add_systems(Update, pictures.before(super::Receive).run_if(|auto: Res<Auto>| auto.on || auto.shots.is_some()));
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
        settings.voice = auto.voice;
    }
    if let Some(server) = &auto.server {
        settings.server = server.clone();
    }
    if let Some(name) = &auto.name {
        settings.player_name = name.clone();
    }
    if let Some(car) = auto.car {
        settings.car = car;
    }
    if auto.alone {
        let setup = auto.setup();
        requests.write(Request::Alone(setup, protocol::Bots { count: auto.bots, skill: protocol::Skill::Normal }));
    } else if auto.create {
        requests.write(Request::Create);
    } else if let Some(code) = auto.join.as_ref().filter(|code| *code != "first") {
        requests.write(Request::Join(code.clone()));
    }
}

/// Not before the graphics card is ready, or the race begins without a picture.
fn set_off(
    auto: Res<Auto>,
    warming: Res<crate::warm::Warming>,
    mut settings: ResMut<Settings>,
    mut requests: MessageWriter<Request>,
    mut gone: Local<bool>,
) {
    if warming.is_on() || std::mem::replace(&mut *gone, true) {
        return;
    }
    settings.solo = auto.setup();
    let bots = protocol::Bots { count: settings.rivals.count.max(3), ..settings.rivals };
    requests.write(Request::Alone(settings.solo, bots));
}

fn lobby(
    mut auto: ResMut<Auto>,
    session: Res<Session>,
    mut game: ResMut<Game>,
    mut requests: MessageWriter<Request>,
    mut stage: Local<u8>,
    mut said: Local<Option<String>>,
    mut lies: Local<(bool, bool, usize, usize, usize)>,
) {
    if session.error != *said {
        *said = session.error.clone();
        println!("net: {}", session.error.as_deref().unwrap_or("fine"));
    }
    if session.status == Status::Playing {
        if game.world.clock > auto.tip && game.world.foot.is_none() {
            auto.tip = f32::MAX;
            let car = &mut game.world.car;
            *car = car.clone().tilted(car.fall.y + 0.3, sim::Tilt { roll: 3.0, ..default() });
        }
        let lying = (game.world.car.is_overturned(), game.world.is_overturned(game.world.ride), session.remotes.iter().filter(|r| r.lies).count(), game.world.loose.iter().filter(|l| game.world.is_overturned(l.vehicle)).count(), game.world.heavers.len());
        if lying != *lies {
            *lies = lying;
            println!("net: {:.1} s: lies {}, left lying {}, sees {} lie and {} left, {} busy", game.world.clock, lying.0, lying.1, lying.2, lying.3, lying.4);
        }
        // Joined bots set off a little later, or everyone would drive the same line.
        game.bot = !game.onlooker && (auto.create || auto.alone || game.world.clock > 0.5);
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
            requests.write(Request::SetSetup(auto.setup()));
            requests.write(Request::SetBots(protocol::Bots { count: auto.bots, skill: protocol::Skill::Normal }));
        }
    }
    if auto.create
        && *stage == 1
        && room.players.iter().filter(|p| !p.bot).count() >= auto.players
        && room.players.iter().all(|p| p.ready)
    {
        *stage = 2;
        requests.write(Request::Start);
    }
}

/// Between the events of Party Night, and at its end.
fn night(
    mut commands: Commands,
    auto: Res<Auto>,
    canvas: Res<crate::offscreen::Canvas>,
    (session, time, settings): (Res<Session>, Res<Time<Real>>, Res<Settings>),
    mut podium: ResMut<crate::podium::Shows>,
    mut requests: MessageWriter<Request>,
    mut stage: Local<(String, f32, u8)>,
) {
    use protocol::Stage;
    let Some(room) = session.played().filter(|_| matches!(session.status, Status::Between | Status::Results)) else {
        stage.0.clear();
        return;
    };
    let Some(night) = room.night else { return };
    let name = match night.stage {
        Stage::Standings { .. } => "standings",
        Stage::Picking { .. } => "picking",
        Stage::Reveal { .. } => "reveal",
        Stage::Over => "over",
        Stage::Playing => return,
    };
    let (key, now) = (format!("{}-{name}", night.event), time.elapsed_secs());
    if stage.0 != key {
        *stage = (key.clone(), now, 0);
        // Without times, so that two copies of the game can be compared.
        let what = match night.stage {
            Stage::Picking { picker, offers, .. } => format!("{picker} of {offers:?}"),
            Stage::Reveal { silly, by, .. } => format!("{silly:?} by {by}"),
            _ => room.standings().iter().map(|(place, p)| format!("{}. {} {:?}", place + 1, p.name, p.points)).collect::<Vec<_>>().join(", "),
        };
        println!("night: {key} {what}");
    }
    let (age, step) = (now - stage.1, stage.2);
    // When to do something, and which picture to take.
    let steps: &[f32] = if name == "over" { &[1.0, 3.0, 5.5, 8.0] } else { &[1.0, 2.2] };
    if !steps.get(usize::from(step)).is_some_and(|at| age > *at) {
        return;
    }
    stage.2 += 1;
    if let Some(dir) = auto.shots.as_ref().filter(|_| step == 0 || name == "over") {
        // Whoever came late has made none yet.
        let _ = std::fs::create_dir_all(dir);
        commands.spawn(canvas.shot()).observe(save_to_disk(format!("{dir}/night-{key}-{step}.png")));
    }
    match night.stage {
        Stage::Standings { .. } if step == 1 => drop(requests.write(Request::SetReady(true))),
        Stage::Picking { picker, offers, .. } if step == 1 && picker == room.you => {
            let some = offers.iter().flatten().count().max(1);
            requests.write(Request::PickRule(night.event % some as u8));
        }
        Stage::Over if step == 1 && !auto.create => podium.cheer(settings.emotes[1].emote(&settings), &session, &mut requests),
        Stage::Over if step == 2 && auto.create => podium.cheer(settings.emotes[0].emote(&settings), &session, &mut requests),
        _ => {}
    }
}

/// `open NAME [PASSWORD]`, `enter CODE [PASSWORD]`, `ready`, `start`, `close` for a Car Meet, `cards sit|bet|hit|stand|double|split|rise [N]` and `poker sit|call|fold|half|pot|all|rise [N]` in the casino, `count [off]`, `play golf|race|getaway COURSE`, `back`, `again`,
/// `leave`, `out NAME` and `host NAME` to remove somebody or make them the host,
/// `say WORDS`, `watch [off]`, `hear [nearby|off]`, `shot FILE`, `hide on|off`, `look` as on opening the friends page, `code`, and with a
/// friend code: `ask`. With the name of somebody: `yes`, `no`, `meet` to ask a player in the
/// same lobby, `remove`, `block`, `unblock`, `invite`, `take` their invitation, `follow`.
fn obey(
    mut commands: Commands,
    (auto, canvas): (Res<Auto>, Res<crate::offscreen::Canvas>),
    session: Res<Session>,
    mut settings: ResMut<Settings>,
    mut friends: ResMut<crate::friends::Friends>,
    mut requests: MessageWriter<Request>,
    mut exit: MessageWriter<AppExit>,
    (mut printed, mut lobby_printed): (Local<String>, Local<String>),
    mut playing: ResMut<crate::lot::casino::table::Playing>,
) {
    let Some(orders) = &auto.orders else { return };
    let password = |p: Option<&str>| protocol::Password(p.unwrap_or("").into());
    let table = session.room.as_ref().and_then(|r| r.table.as_ref());
    let mut puts_down = |wish: &Request| playing.puts_down(wish, table, session.room.as_ref().map_or(u8::MAX, |r| r.you));
    for line in orders.lock().unwrap().try_iter() {
        let (order, rest) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        let mut parts = rest.split(' ');
        let (first, second) = (parts.next().unwrap_or(""), parts.next());
        let all = friends.entries(&session).into_iter().chain(friends.blocked());
        let known = all.into_iter().find(|e| e.name == rest).map(|e| e.code);
        let who = known.or_else(|| session.room.iter().flat_map(|r| &r.players).find(|p| p.name == rest)?.who);
        match (order, who) {
            ("open", _) => drop(requests.write(Request::Open { name: first.into(), password: password(second) })),
            ("enter", _) => drop(requests.write(match second {
                Some(_) => Request::Unlock { code: first.into(), password: password(second) },
                None => Request::Join(first.into()),
            })),
            ("ready", _) => drop(requests.write(Request::SetReady(true))),
            ("close", _) => drop(requests.write(Request::CloseMeet)),
            ("poker", _) => {
                use protocol::poker::{Choice, Wish};
                let now = session.room.as_ref().and_then(|r| r.poker.as_ref()?.moment(r.poker.as_ref()?.seat_of(r.you)?));
                let then = now.unwrap_or(protocol::cards::Moment { round: 0, part: 0, cards: 0 });
                let wish = match first {
                    "sit" => Wish::Sit(second.and_then(|n| n.parse().ok()).unwrap_or(0), protocol::poker::BRINGS),
                    "fold" => Wish::Play(Choice::Fold, then),
                    "half" => Wish::Play(Choice::Half, then),
                    "pot" => Wish::Play(Choice::Pot, then),
                    "all" => Wish::Play(Choice::AllIn, then),
                    "rise" => Wish::Rise,
                    _ => Wish::Play(Choice::Call, then),
                };
                let wish = Request::Poker(wish);
                puts_down(&wish);
                requests.write(wish);
                println!("net: {} points, poker {:?}", settings.style_points, session.room.as_ref().and_then(|r| r.poker.as_ref()));
            }
            ("slots", _) => {
                use protocol::slots::Wish;
                let wish = match first {
                    "sit" => Wish::Sit(second.and_then(|n| n.parse().ok()).unwrap_or(0)),
                    "rise" => Wish::Rise,
                    "dig" => Wish::Dig(second.and_then(|n| n.parse().ok()).unwrap_or(0)),
                    "putt" => Wish::Putt(second.and_then(|n| n.parse().ok()).unwrap_or(0)),
                    "drive" => Wish::Drive(second.and_then(|n| n.parse().ok()).unwrap_or(0)),
                    _ => Wish::Pull,
                };
                let wish = Request::Slots(wish);
                puts_down(&wish);
                requests.write(wish);
                println!("net: {} points, slots {:?}", settings.style_points, session.room.as_ref().map(|r| &r.slots));
            }
            ("cards", _) => {
                use protocol::cards::{Choice, Moment, Wish};
                let now = session.room.as_ref().and_then(|r| r.table.as_ref()?.moment(r.you));
                let then = now.unwrap_or(Moment { round: 0, part: 0, cards: 0 });
                let number = second.and_then(|n| n.parse::<u16>().ok()).unwrap_or(0);
                let wish = match first {
                    "sit" => Wish::Sit(number as u8),
                    "bet" => Wish::Bet(number),
                    "hit" => Wish::Play(Choice::Hit, then),
                    "double" => Wish::Play(Choice::Double, then),
                    "split" => Wish::Play(Choice::Split, then),
                    "rise" => Wish::Rise,
                    _ => Wish::Play(Choice::Stand, then),
                };
                let wish = Request::Table(wish);
                puts_down(&wish);
                requests.write(wish);
                println!("net: {} points, table {:?}", settings.style_points, session.room.as_ref().and_then(|r| r.table.as_ref()));
            }
            ("start", _) => drop(requests.write(Request::Start)),
            ("back", _) => drop(requests.write(Request::Back)),
            ("again", _) => {
                requests.write(Request::Back);
                requests.write(Request::SetReady(true));
            }
            ("play", _) => {
                // The mode and the number of a course.
                let road = Road::from_index(second.and_then(|n| n.parse().ok()).unwrap_or(0));
                let (mode, chase) = (if first == "golf" { Mode::Golf } else { Mode::Race }, first == "getaway");
                let wish = crate::net::to_wire(&MatchSetup { mode, road, chase, ..default() }.tidy());
                match session.room.as_ref().filter(|r| r.you == r.host) {
                    Some(r) => drop(requests.write(Request::SetSetup(MatchSetup { mode, road, chase, ..r.setup }.tidy()))),
                    None => drop(requests.write(Request::Suggest(Some(wish.event())))),
                }
            }
            ("count", _) => drop(requests.write(Request::Countdown(rest != "off"))),
            ("out" | "host", _) => {
                let id = session.room.iter().flat_map(|r| &r.players).find(|p| p.name == rest).map(|p| p.id);
                let ask = if order == "out" { Request::Remove } else { Request::MakeHost };
                if let Some(id) = id {
                    requests.write(ask(id));
                }
            }
            ("watch", _) => drop(requests.write(Request::Watch(rest != "off"))),
            ("hear", _) => drop(requests.write(Request::SetHear(if rest == "off" { protocol::Hear::Off } else if rest == "all" { protocol::Hear::All } else if rest == "nearby" { protocol::Hear::Nearby } else { protocol::Hear::Natural }))),
            ("leave", _) => drop(requests.write(Request::Leave)),
            ("say", _) => drop(requests.write(Request::Say(protocol::Say::Text(rest.into())))),
            ("shot", _) => drop(commands.spawn(canvas.shot()).observe(save_to_disk(rest.to_owned()))),
            ("hide", _) => settings.hidden = rest == "on",
            ("look", _) => friends.look(),
            ("quit", _) => drop(exit.write(AppExit::Success)),
            ("code", _) => println!("friends: code {}", friends.code().map_or("none".into(), |c| c.to_string())),
            ("ask", _) => match identity::friends::Code::read(rest) {
                Some(code) => drop(friends.ask(code, "")),
                None => println!("friends: no code {rest}"),
            },
            ("yes", Some(who)) => drop(friends.say_yes(who)),
            ("no", Some(who)) => friends.say_no(who),
            ("meet", Some(who)) => drop(friends.ask(who, rest)),
            ("remove", Some(who)) => friends.remove(who),
            ("block", Some(who)) => friends.block(who, rest),
            ("unblock", Some(who)) => friends.unblock(who),
            ("invite", Some(who)) => friends.invite(who),
            ("take", Some(who)) => friends.accept(who),
            ("follow", Some(who)) => match friends.spot(who) {
                Some(protocol::Spot::Room { code, .. }) => drop(requests.write(Request::Join(code.clone()))),
                _ => println!("friends: {rest} is nowhere"),
            },
            _ => println!("friends: can't {line}"),
        }
    }
    let people: Vec<String> = friends.entries(&session).iter().map(|e| format!("[{} {:?} {:?}]", e.name, e.group, friends.spot(e.code))).collect();
    let room = session.room.as_ref().map(|r| (&r.code, session.status, r.players.iter().map(|p| (&p.name, p.who.is_some())).collect::<Vec<_>>()));
    let blocked: Vec<String> = friends.blocked().into_iter().map(|e| e.name).collect();
    let chat: Vec<&str> = session.chat.iter().map(|l| &*l.text).collect();
    let now = format!("{:?} {} blocked {blocked:?} room {room:?} chat {chat:?} said {:?} {:?}", friends.state, people.join(" "), friends.problem, friends.done);
    if *printed != now {
        println!("friends: {now}");
        *printed = now;
    }
    // What the lobby looks like from here.
    let lobby = session.room.as_ref().map_or("none".into(), |r| {
        let people = r.players.iter().map(|p| {
            let marks = [(p.id == r.host, "host"), (p.ready, "ready"), (p.reading, "reading"), (p.away, "away"), (!p.connected, "lost"), (p.playing, "playing"), (p.watching, "watching")];
            let marks: Vec<&str> = marks.iter().filter(|m| m.0).map(|m| m.1).collect();
            let wins = if p.wins > 0 { format!(" wins{}", p.wins) } else { String::new() };
            let signal = session.signal(p.id).map_or(String::new(), |s| format!(" {s:?}"));
            format!("{}({}{wins}{signal})", p.name, marks.join(" "))
        });
        let wishes = r.players.iter().filter(|p| p.suggests.is_some()).count();
        format!("{:?} {:?} {:?} {} wishes {wishes} counts {}", session.status, r.setup.mode, r.setup.road, people.collect::<Vec<_>>().join(" "), r.counts)
    });
    if *lobby_printed != lobby {
        println!("lobby: {lobby}");
        *lobby_printed = lobby;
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

/// Gestures at the wheel and dances on foot.
fn emote(
    auto: Res<Auto>,
    (game, session, time, groove): (Res<Game>, Res<Session>, Res<Time<Real>>, Res<crate::epic::Groove>),
    settings: Res<Settings>,
    mut emotes: ResMut<Emotes>,
    mut requests: MessageWriter<Request>,
    mut next: Local<(f32, [usize; 2])>,
) {
    let on_foot = game.world.foot.is_some();
    let list: Vec<_> = auto.emotes.iter().filter(|c| matches!(c, Choice::Gesture(_)) != on_foot).collect();
    let now = time.elapsed_secs();
    if session.status != Status::Playing || list.is_empty() || now < next.0 + auto.pause {
        return;
    }
    let turn = &mut next.1[usize::from(on_foot)];
    let what = list[*turn % list.len()].emote(&settings);
    if emotes::start(&mut emotes, what, &game, &groove, true, &mut requests) {
        println!("net: shows {what:?} {}", if on_foot { "on foot" } else { "at the wheel" });
        *turn += 1;
        next.0 = now;
    }
}

/// Of the others while they wave or dance, best from close by.
fn faces(
    mut commands: Commands,
    auto: Res<Auto>,
    canvas: Res<crate::offscreen::Canvas>,
    (session, emotes, time, game): (Res<Session>, Res<Emotes>, Res<Time<Real>>, Res<Game>),
    mut last: Local<f32>,
    mut taken: Local<usize>,
) {
    let Some(dir) = &auto.shots else { return };
    let now = time.elapsed_secs();
    let here = game.world.foot.map_or((game.world.car.x, game.world.car.s), |f| (f.x, f.s));
    let far = |r: &super::Remote| {
        let there = r.foot.map_or((r.car.x, r.car.s), |f| (f.x, f.s));
        (there.0 - here.0).hypot(there.1 - here.1)
    };
    let at_it = session.remotes.iter().filter_map(|r| Some((r, emotes.other(r.id)?, far(r)))).filter(|(_, shown, _)| shown.time() > 1.0);
    let nearest = at_it.min_by(|a, b| a.2.total_cmp(&b.2));
    let Some((r, shown, far)) = nearest.filter(|n| *taken < 40 && now > *last + if n.2 < 14.0 { 1.5 } else { 8.0 }) else { return };
    let place = if r.foot.is_some() { "foot" } else { "wheel" };
    println!("net: sees {:?} {place} {far:.0} m away", shown.emote);
    commands.spawn(canvas.shot()).observe(save_to_disk(format!("{dir}/emote-{:02}-{place}-{far:.0}m.png", *taken)));
    (*last, *taken) = (now, *taken + 1);
}

/// In Cut Up: watches somebody for a while after every other wreck, and then goes again.
fn runs(
    mut commands: Commands,
    auto: Res<Auto>,
    canvas: Res<crate::offscreen::Canvas>,
    session: Res<Session>,
    mut game: ResMut<Game>,
    mut taken: Local<Vec<String>>,
    mut wrecks: Local<(u32, bool)>,
) {
    if !crate::highway::may_go_again(&game, &session) {
        wrecks.1 = false;
        return;
    }
    if !std::mem::replace(&mut wrecks.1, true) {
        wrecks.0 += 1;
        println!("net: run {} ends with {} points, the best was {}", wrecks.0, game.world.points(), session.own_best());
    }
    let age = game.wreck.map_or(0.0, |w| w.age);
    let (near, watches) = (crate::highway::nearest(&game, &session), wrecks.0 % 2 == 1);
    let mut what = (age > 2.0).then_some("card");
    if watches && age > 2.5 {
        if game.spectates.is_none() {
            game.spectates = session.runners.iter().find(|r| r.going).map(|r| r.id);
        }
        what = [(3.0, "watch-a"), (5.5, "watch-b"), (8.0, "watch-c")].iter().rfind(|w| age > w.0 && game.spectated.is_some()).map(|w| w.1);
    }
    if let Some((what, dir)) = what.zip(auto.shots.as_ref()) {
        let name = format!("run-{}-{what}", wrecks.0);
        if !taken.contains(&name) {
            println!("net: picture {name}, watches {:?} at {near:?} m, lap {}", game.spectates, game.world.base());
            commands.spawn(canvas.shot()).observe(save_to_disk(format!("{dir}/{name}.png")));
            taken.push(name);
        }
    }
    if age > if watches { 9.0 } else { 2.5 } {
        game.go_again(near);
        println!("net: goes again at {:.0} m of lap {}, a friend was at {near:?}", game.world.car.s, game.world.base());
    }
}

/// The moments of Getaway, each once a round, and what became of it.
fn raids(
    mut commands: Commands,
    auto: Res<Auto>,
    canvas: Res<crate::offscreen::Canvas>,
    session: Res<Session>,
    game: Res<Game>,
    mut taken: Local<(u8, Vec<&'static str>, u8, u32)>,
    mut filmed: Local<u32>,
    mut exit: MessageWriter<AppExit>,
) {
    let w = &game.world;
    let (Some(chase), Some(heist)) = (w.chase, session.played().and_then(|r| r.heist)) else { return };
    if session.status != Status::Playing {
        return;
    }
    if taken.0 != heist.round + 1 {
        *taken = (heist.round + 1, Vec::new(), chase.bags, 0);
        println!("net: round {} of {}, {} runs, we are {}", heist.round + 1, heist.of, heist.robber, if w.is_robber() { "the robber" } else { "police" });
    }
    // The world stands still for a moment when a round is over, but its steps go on.
    let since = w.tick as f32 * sim::DT - sim::GO_TICK as f32 * sim::DT;
    if let Some(((_, from, to), dir)) = auto.film.zip(auto.shots.as_ref()).filter(|(f, _)| f.0 == heist.round + 1 && (f.1..f.2).contains(&since)) {
        let picture = ((since - from) * 24.0) as u32 + 1;
        if picture > *filmed && from < to {
            *filmed = picture;
            commands.spawn(canvas.shot()).observe(save_to_disk(format!("{dir}/film-{picture:05}.png")));
        }
    }
    let here = w.foot.map_or((w.car.x, w.car.s), |f| (f.x, f.s));
    let far = |s: f32| (s - here.1).abs();
    let robber = if w.is_robber() { 0.0 } else { session.remotes.iter().find(|r| r.id == chase.robber).map_or(f32::MAX, |r| far(r.car.s)) };
    let near = session.remotes.iter().map(|r| (r.car.x - here.0).hypot(r.car.s - here.1)).fold(f32::MAX, f32::min);
    if chase.ending.is_some() && taken.3 == 0 {
        println!("net: {:?} after {:.0} s, bags {}, points {:?}", chase.ending, w.clock, chase.bags, chase.points);
        taken.3 = w.tick;
    }
    let left = (sim::GO_TICK as f32 - w.tick as f32) * sim::DT;
    let moments = [
        ("intro", left < 7.5 && left > 4.0),
        ("countdown", left < 1.5 && left > 0.0),
        ("go", w.clock > 1.5),
        ("bag", chase.bags < taken.2 && robber < 40.0),
        ("close", near < 12.0 && w.clock > 6.0),
        ("bar", chase.bar > 0.3 && robber < 30.0),
        ("nearly", chase.bar > 0.8 && robber < 30.0),
        ("spikes", chase.spikes.is_some_and(|s| !s.used && far(s.s) < 60.0)),
        ("swap", chase.unknown > w.tick),
        ("lost", !chase.in_sight && w.clock > 8.0),
        ("van", chase.van.is_some_and(|s| far(s) < 45.0)),
        ("end", taken.3 > 0 && w.tick > taken.3 + sim::TICK_RATE),
    ];
    taken.2 = chase.bags;
    for (name, _) in moments.into_iter().filter(|m| m.1) {
        if taken.1.contains(&name) {
            continue;
        }
        taken.1.push(name);
        let who = if w.is_robber() { "robber" } else { "police" };
        println!("net: {name} at {:.1} s, nearest {near:.0} m", w.clock);
        if let Some(dir) = &auto.shots {
            commands.spawn(canvas.shot()).observe(save_to_disk(format!("{dir}/{}-{who}-{name}.png", heist.round + 1)));
        }
    }
    if !auto.clips && taken.3 > 0 && w.tick > taken.3 + 3 * sim::TICK_RATE && heist.round + 1 >= auto.rounds {
        exit.write(AppExit::Success);
    }
}

fn pictures(
    mut commands: Commands,
    auto: Res<Auto>,
    canvas: Res<crate::offscreen::Canvas>,
    session: Res<Session>,
    (game, laps): (Res<Game>, Res<crate::dirt::Laps>),
    time: Res<Time<Real>>,
    mut taken: Local<usize>,
    mut early: Local<usize>,
    mut cheers: Local<Vec<(u8, f32, u8)>>,
    mut last: Local<f32>,
    mut green: Local<Vec<String>>,
    (mut done, mut event): (Local<Option<f32>>, Local<Option<u8>>),
    mut exit: MessageWriter<AppExit>,
) {
    let now = time.elapsed_secs();
    let results = session.status == Status::Results;
    if results && done.is_none() {
        *done = Some(now);
        for p in session.played().iter().flat_map(|r| &r.players) {
            println!("net: result {} {:?}", p.name, p.result);
        }
    }
    // A ceremony takes a little longer.
    let patience = if session.card.as_ref().is_some_and(|c| c.is_ceremony()) { 7.0 } else { 0.0 };
    let ended = done.is_some_and(|t| now - t > 1.5 + patience);
    // Whoever takes orders is told when to go.
    if ended && auto.orders.is_none() && !auto.clips && done.is_some_and(|t| now - t > 4.0 + patience) {
        exit.write(AppExit::Success);
    }
    let Some(dir) = auto.shots.as_ref().filter(|_| game.actor.is_none()) else { return };
    // Every event of Party Night has a folder of its own.
    let night = session.room.as_ref().and_then(|r| r.night).filter(|_| session.status == Status::Playing).map(|n| n.event);
    if night.is_some() && *event != night {
        *event = night;
        (*taken, *early) = (0, 0);
        green.clear();
        cheers.clear();
        let _ = std::fs::create_dir_all(format!("{dir}/event-{}", night.unwrap_or(0) + 1));
    }
    let dir = &event.map_or(dir.clone(), |n| format!("{dir}/event-{}", n + 1));
    // Mostly when another car is right ahead or in view.
    let w = &game.world;
    if let Some(round) = w.putt.filter(|_| w.tick > sim::GO_TICK && session.status == Status::Playing) {
        // Some of every hole.
        let ticks = round.ticks(w.tick) / sim::TICK_RATE;
        let what = match round.next {
            Some((_, at)) if round.done => (at < w.tick + 3 * sim::TICK_RATE).then_some("card"),
            _ if round.done => round.watching.then_some(if game.spectated.is_some() { "watch" } else { "wait" }),
            _ => (ticks % 12 == 3).then_some(["a", "b", "c", "d"][(ticks / 12) as usize % 4]),
        };
        let name = what.map(|what| format!("hole-{}-{what}", round.hole + 1)).filter(|n| !green.contains(n));
        if let Some(name) = name {
            commands.spawn(canvas.shot()).observe(save_to_disk(format!("{dir}/{name}.png")));
            green.push(name);
        }
    }
    // Right after every lap, with what is said about it.
    let lap = format!("lap-{}", laps.done.len());
    if !laps.done.is_empty() && w.clock - laps.done.iter().sum::<f32>() > 1.0 && !green.contains(&lap) {
        println!("net: laps {:?}", laps.done);
        commands.spawn(canvas.shot()).observe(save_to_disk(format!("{dir}/{lap}.png")));
        green.push(lap);
    }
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
    // What goes off when somebody makes it, as everybody else sees it.
    for player in session.room.iter().flat_map(|r| &r.players) {
        if player.result.is_some_and(|r| r.holed) && !cheers.iter().any(|c| c.0 == player.id) {
            cheers.push((player.id, now, 0));
        }
    }
    for (id, since, n) in cheers.iter_mut().filter(|c| c.2 < 3) {
        if now - *since > 1.2 + *n as f32 * 1.3 {
            commands.spawn(canvas.shot()).observe(save_to_disk(format!("{dir}/cheer-{id}-{n}.png")));
            *n += 1;
        }
    }
    let every = match nearest {
        ..18.0 => 0.7,
        ..70.0 => 4.0,
        _ => 14.0,
    };
    let due = playing && w.putt.is_none() && w.chase.is_none() && now - *last > every;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_normal_start_changes_no_setting() {
        let kept = Settings { voice: true, ..default() };
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin).init_state::<Screen>().add_message::<Request>();
        app.insert_resource(Auto::new(&[])).insert_resource(kept.clone()).add_systems(Startup, enter);
        app.update();
        assert_eq!(*app.world().resource::<Settings>(), kept);
    }
}
