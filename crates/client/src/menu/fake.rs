//! `--fake-lobby`: a pretend server, for building and photographing the lobby.
//! Joining with the code FULL shows an error. The password of locked lobbies is "beer".

use bevy::prelude::*;
use identity::{Identity, friends::Code};
use protocol::{Evening, Invitation, Night, Rule, Silly, Stage, Tie, Way, Who, Wish, Word};
use sim::{CarKind, Mode, Phase, putt};

use super::Menu;
use crate::{
    Game,
    boards::Boards,
    friends::{Friends, book::{Bond, Person}},
    net::{Find, Left, Listing, Player, PlayerResult, Request, Room, Said, Session, Status},
    settings::{MatchSetup, Screen, Settings},
    shop::Wear,
};

pub fn plugin(app: &mut App) {
    app.init_resource::<Session>().init_resource::<Plan>().add_message::<Request>().add_systems(PreUpdate, (serve, records, friends));
}

/// Who sits in this seat of every lobby here.
pub fn code(id: u8) -> Code {
    Code([0x40 + id; 16])
}

/// As if the time for what is on had run out.
pub fn go_on(w: &mut World) {
    w.resource_mut::<Plan>().wait = 0.0;
}

/// The friends of the pretend player. Bruno is in the lobbies too.
pub const MIKA: Code = Code([0xa1; 16]);
pub const WIDE: Code = Code([0xb2; 16]);
pub const JO: Code = Code([0xc3; 16]);
pub const OTHER_JO: Code = Code([0xc4; 16]);
pub const SKIP: Code = Code([0xd5; 16]);
pub const BRUNO: Code = Code([0x41; 16]);

pub fn room(code: &str, name: &str, players: u8, playing: bool, locked: bool) -> protocol::Spot {
    protocol::Spot::Room { code: code.into(), name: name.into(), playing, locked, players, seats: 4 }
}

/// As if this friend had come, or gone somewhere else.
pub fn comes(w: &mut World, who: Code, name: &str, place: protocol::Spot) {
    w.resource_scope(|w, mut friends: Mut<Friends>| {
        let tie: Tie = friends.tie_of(who);
        let who: Who = who.0;
        friends.pretend_word(Word::Here { tie, who, name: name.into(), place }, w.resource::<Settings>());
    });
}

/// As if this friend had sent an invitation.
pub fn invites(w: &mut World, who: Code, lobby: &str) {
    w.resource_scope(|w, mut friends: Mut<Friends>| {
        let invitation = Invitation { number: 7, from: friends.tie_of(who), lobby: lobby.into(), locked: false };
        friends.pretend_word(Word::Invited(invitation), w.resource::<Settings>());
    });
}

/// The other side of everything about friends.
fn friends(mut friends: ResMut<Friends>, settings: Res<Settings>, mut known: Local<bool>) {
    if !std::mem::replace(&mut *known, true) {
        // Always the same one, as its code is in the pictures. Nobody else ever hears of it.
        let Ok(player) = Identity::from_seed(&[7; _]) else { return };
        friends.pretend(player.into(), |book| {
            let friend = |n: u8| Bond::Friend { numbers: vec![[n; 16]], owe: None };
            let mut add = |code, name: &str, bond| drop(book.people.insert(code, Person { name: name.into(), bond }));
            for (n, code, name) in [(1, MIKA, "Mika"), (2, WIDE, "WWWWWWWWWWWWWWWW"), (3, JO, "Jo"), (4, BRUNO, "Bruno")] {
                add(code, name, friend(n));
            }
            add(OTHER_JO, "Jo", Bond::Asked([5; 16]));
            add(SKIP, "Skip", Bond::Wants([6; 16]));
        });
        let wide = "W".repeat(protocol::LOBBY_NAME_LENGTH);
        for (who, name, place) in [
            (MIKA, "Mika", room("FFFFF", "Tea and slices", 1, false, false)),
            (WIDE, "WWWWWWWWWWWWWWWW", room("DDDDD", &wide, 1, true, true)),
            (JO, "Jo", protocol::Spot::Alone),
        ] {
            let tie = friends.tie_of(who);
            friends.pretend_word(Word::Here { tie, who: who.0, name: name.into(), place }, &settings);
        }
    }
    for wish in friends.pretend_errands() {
        match wish {
            Wish::Invite(tie) => friends.pretend_word(Word::Asked { tie, sent: true }, &settings),
            Wish::Accept(number) => {
                let way = Ok(Way { code: "GGGGG".into(), pass: Some([1; 16]) });
                friends.pretend_word(Word::Go { number, way }, &settings);
            }
            _ => {}
        }
    }
}

fn player(id: u8, name: &str, ready: bool) -> Player {
    Player { id, who: Some(code(id)), name: name.into(), color: id, car: CarKind::from_index(id * 2 + 1), driver: crate::people::cast::look(id as usize), plate: default(), wear: wear(id), bot: false, ready, connected: true, away: false, reading: false, suggests: None, deaths: 0, playing: false, watching: false, wins: [2, 1, 0, 12][usize::from(id) % 4], card: default(), best: 0, points: default(), result: None, cuts: u32::from(id) * 37, rival: Some(crate::people::cast::look(id as usize + 3)) }
}

/// A computer opponent.
fn bot(id: u8, name: &str) -> Player {
    Player { who: None, bot: true, car: CarKind::Coupe, wear: default(), ..player(id, name, true) }
}

/// The others have been to the shop.
fn wear(id: u8) -> Wear {
    let all = ["flames golden glow_amber plate_night", "lilac halftone donut ball_stars trail_confetti", "cow whitewall"];
    all.get(id as usize).map_or(default(), |keys| Wear::from_text(keys))
}

/// How the players do at mini golf, and in how many seconds.
const CARDS: [([u8; putt::HOLES], u32); 4] = [
    ([2, 3, 1, 3, 4, 2, 3, 5, 4], 301),
    ([3, 2, 4, 10, 3, 3, 6, 4, 10], 412),
    ([2, 1, 3, 4, 5, 3, 2, 4, 3], 288),
    ([4, 5, 3, 10, 6, 4, 5, 7, 10], 530),
];

fn result(mode: Mode, time: f32, strokes: u32, style: u32, holed: bool) -> Option<PlayerResult> {
    let (strokes, style_strokes) = if mode == Mode::Golf { (strokes, style) } else { (0, 0) };
    let score = time + (strokes - style_strokes) as f32 * sim::STROKE_SECONDS;
    Some(PlayerResult { time, strokes, style_strokes, score, points: 0, holed, won: None })
}

/// What happens next, and when.
#[derive(Resource, Default)]
struct Plan {
    wait: f32,
    join: Option<String>,
    password: String,
    /// For the next lobby that is opened.
    name: String,
    looked: bool,
}

/// Leaderboards with something on every board but those of matches in the rain.
fn records(mut boards: ResMut<Boards>, mut game: ResMut<Game>, mut next: ResMut<NextState<Screen>>) {
    let query = protocol::Query { me: None, ..boards.query() };
    let cars: Vec<_> = CarKind::GARAGE.map(CarKind::index).into_iter().filter(|c| query.class.has(*c)).collect();
    let row = |i: u32| {
        // That of the scooter is in the README.
        let first = if query.class == protocol::Class::One(CarKind::Scooter.index()) { "Robin" } else { "WWWWWWWWWWWWWWWW" };
        let name = [first, "Mika", "", "Bruno", "Jo"][i as usize % 5];
        protocol::Row {
            rank: i + 1,
            number: i.into(),
            name: name.into(),
            tag: if name.is_empty() { [0; 4] } else { [i as u8 * 7, 0xc4, 0, 0] },
            car: cars[i as usize % cars.len()],
            ticks: 14_000 + 311 * i,
            strokes: match sim::Road::from_index(query.board.road) {
                sim::Road::PuttPalace => 24 + i as u16,
                sim::Road::CutUp => 58_210 - 1_311 * i as u16,
                _ if query.board.mode == protocol::Mode::Golf => 6,
                _ => 0,
            },
            style_strokes: 0,
            replay: query.board.solo && i < 10,
            you: i == 7,
        }
    };
    let empty = !query.board.solo && query.board.weather == 1;
    let rows: Vec<_> = (0..if empty { 0 } else { 24 }).map(row).collect();
    let total = rows.len() as u32;
    let you = rows.get(7).cloned();
    let whose = boards.pretend(Some(protocol::Listing { query, rows, you, total, rules: vec![query.class.rules()] }));
    if let Some(who) = whose {
        let setup = sim::Setup { road: default(), mode: Mode::Race, density: 0, car: CarKind::Coupe, harm: default(), weather: default(), tires: default(), seed: 4 };
        let (mut world, mut recorder) = (setup.world(), sim::Recorder::new(setup));
        while world.phase != Phase::Done {
            let input = recorder.take(sim::bot::drive(&world));
            world.step(input, &mut Vec::new());
        }
        if let Some(round) = recorder.finish(&world) {
            game.watch(&round, who);
            next.set(Screen::Playing);
        }
    }
}

fn listing() -> Listing {
    let lobby = |code: &str, name: &str, players: u8, locked: bool| protocol::Lobby {
        code: code.into(),
        name: name.into(),
        mode: if players == 2 { protocol::Mode::Race } else { protocol::Mode::Golf },
        road: players % 2,
        players,
        bots: if players < 3 { players } else { 0 },
        seats: 4,
        playing: players == 3,
        locked,
        permanent: name.contains("race"),
    };
    let lobbies = vec![
        lobby("CCCCC", "Coast race", 2, false),
        lobby("DDDDD", "WWWWWWWWWWWWWWWWWWWWWWWW", 1, true),
        lobby("EEEEE", "Bruno's lobby", 3, false),
        lobby("FFFFF", "Tea and slices", 1, false),
        lobby("GGGGG", "Late shift", 2, true),
        lobby("HHHHH", "Beginners", 1, false),
        lobby("JJJJJ", "Jo's lobby", 4, false),
        lobby("KKKKK", "Holes and potholes", 4, false),
        lobby("LLLLL", "Last one", 4, true),
    ];
    Listing {
        find: Find::Online,
        lobbies,
        players: 22,
        max_players: 64,
        may_create: true,
        ping_ms: Some(38.0),
        ..default()
    }
}

/// Back to the list, of the same server.
fn outside(session: &Session) -> Session {
    let house = session.listing.house.clone();
    let left = session.room.as_ref().map(|r| Left { server: SERVER.into(), code: r.code.clone(), name: r.name.clone() });
    Session { listing: Listing { house, ..listing() }, left, ..default() }
}

/// Its address.
const SERVER: &str = "golf.example.com";

/// Shows how it went, while the lobby goes on behind it.
fn over(session: &mut Session) {
    (session.status, session.card) = (Status::Results, session.room.clone());
    for p in session.room.iter_mut().flat_map(|r| &mut r.players).filter(|p| !p.bot) {
        (p.reading, p.result, p.playing) = (true, None, false);
        p.ready &= p.id != 0;
    }
}

const fn event(mode: protocol::Mode, road: sim::Road) -> protocol::Event {
    protocol::Event { mode, road: road as u8 }
}

/// What every Party Night here consists of, and the points of the players.
const EVENING: [protocol::Event; protocol::EVENTS] = [
    event(protocol::Mode::Race, sim::Road::CoastBends),
    event(protocol::Mode::Golf, sim::Road::PuttPalace),
    event(protocol::Mode::Golf, sim::Road::RoughSide),
    event(protocol::Mode::Race, sim::Road::CutUp),
    event(protocol::Mode::Race, sim::Road::QuarryDrop),
];
const POINTS: [[u8; 6]; protocol::EVENTS] = [[1, 5, 3, 2, 0, 0], [5, 2, 1, 3, 0, 1], [3, 1, 5, 2, 1, 0], [5, 3, 1, 2, 0, 0], [6, 10, 2, 4, 0, 1]];

/// The rounds down the hill after the first.
const TWISTS: [Rule; protocol::HILL_ROUNDS - 1] = [Rule::Fore, Rule::Fog, Rule::Oncoming];
const LOTS: [sim::CarKind; 6] = [sim::CarKind::Bus, sim::CarKind::GolfCart, sim::CarKind::ShotCaller, sim::CarKind::Cruiser, sim::CarKind::Taxi, sim::CarKind::Woodie];

/// Shows the next one, and what everybody drives in it. The first is on at once.
fn draws(session: &mut Session, event: u8, plan: &mut Plan, automated: bool) {
    let Some(room) = &mut session.room else { return };
    let hill = protocol::Event { mode: room.setup.kind(), road: sim::Road::Downhill.index() };
    let twist = event.checked_sub(1).map(|i| Silly { rule: TWISTS[usize::from(i)], leader: protocol::NOBODY });
    let stage = twist.map_or(Stage::Playing, |silly| Stage::Reveal { until: 0, silly, by: protocol::NOBODY });
    room.night = Some(Night { event, events: protocol::HILL_ROUNDS as u8, plan: [hill; protocol::EVENTS], stage });
    room.players.iter_mut().enumerate().for_each(|(i, p)| p.car = LOTS[(i + usize::from(event)) % LOTS.len()]);
    if twist.is_none() {
        room.setup = part(room.setup, 0, None);
        room.players.iter_mut().for_each(|p| (p.playing, p.card, p.result) = (true, default(), None));
        (session.status, plan.wait) = (Status::Playing, if automated { f32::INFINITY } else { 20.0 });
        return;
    }
    (session.status, plan.wait) = (Status::Between, 7.0);
}

fn part(setup: MatchSetup, at: usize, silly: Option<Silly>) -> MatchSetup {
    if setup.is_downhill() {
        return MatchSetup { evening: Evening::Part, silly, ..setup };
    }
    let event = EVENING[at];
    MatchSetup { mode: event.mode.into(), road: sim::Road::from_index(event.road), carts: false, evening: Evening::Part, silly, ..setup }
}

fn event_over(session: &mut Session, plan: &mut Plan, automated: bool) {
    let Some(room) = &mut session.room else { return };
    let Some(night) = &mut room.night else { return };
    let at = usize::from(night.event);
    for (p, n) in room.players.iter_mut().zip(POINTS[at]) {
        (p.points[at], p.ready, p.playing) = (n, p.bot, false);
        p.result = result(Mode::Race, 80.0, 0, 0, true);
    }
    night.event += 1;
    plan.wait = if automated { f32::INFINITY } else { 9.0 };
    if night.event == night.events {
        night.stage = Stage::Over;
        over(session);
        if let Some(room) = &mut session.room {
            let evening = if room.setup.is_downhill() { default() } else { Evening::Whole };
            (room.night, room.setup) = (None, MatchSetup { evening, silly: None, ..room.setup }.tidy());
        }
    } else {
        (session.status, night.stage) = (Status::Between, Stage::Standings { until: 0 });
    }
}

fn picks(session: &mut Session, plan: &mut Plan) {
    let Some(room) = &mut session.room else { return };
    if let Some(night) = room.night.filter(|n| n.is_downhill()) {
        return draws(session, night.event, plan, false);
    }
    let picker = room.standings().last().map_or(protocol::NOBODY, |s| s.1.id);
    let Some(night) = &mut room.night else { return };
    let offers = if night.event % 2 == 1 { [Rule::Bus, Rule::IceCream, Rule::Ice] } else { [Rule::Ice, Rule::NoBrakes, Rule::Mirror] };
    night.stage = Stage::Picking { until: 0, picker, offers: offers.map(Some) };
    plan.wait = 12.0;
}

fn reveals(session: &mut Session, which: Option<u8>, plan: &mut Plan) {
    let Some(room) = &mut session.room else { return };
    let leader = room.standings().first().map_or(protocol::NOBODY, |s| s.1.id);
    let Some(night) = &mut room.night else { return };
    let Stage::Picking { picker, offers, .. } = night.stage else { return };
    let Some(rule) = offers.get(usize::from(which.unwrap_or(0))).copied().flatten() else { return };
    night.stage = Stage::Reveal { until: 0, silly: Silly { rule, leader }, by: if which.is_some() { picker } else { protocol::NOBODY } };
    plan.wait = 4.5;
}

fn serve(
    mut requests: MessageReader<Request>,
    mut session: ResMut<Session>,
    settings: Res<Settings>,
    mut game: ResMut<Game>,
    menu: Res<Menu>,
    time: Res<Time<Real>>,
    mut plan: ResMut<Plan>,
) {
    let session = &mut *session;
    let was = session.status;
    let say = |session: &mut Session, from: u8, text: &str| {
        let number = session.chat.last().map_or(1, |l| l.number + 1);
        let player = session.room.iter().flat_map(|r| &r.players).find(|p| p.id == from);
        let Some((name, color)) = player.map(|p| (p.name.clone(), p.color)) else { return };
        let at = time.last_update().unwrap_or_else(std::time::Instant::now);
        session.chat.push(Said { number, from, name, color, text: text.into(), phrase: false, at });
    };
    plan.wait -= time.delta_secs().min(0.1);
    if !std::mem::replace(&mut plan.looked, true) {
        session.listing = listing();
    }
    for request in requests.read() {
        let you = session.room.as_ref().map_or(0, |r| r.you);
        let hill = session.room.as_ref().is_some_and(|r| r.setup.is_downhill());
        let me = session.room.as_mut().and_then(|r| r.players.iter_mut().find(|p| p.id == you));
        match request {
            Request::Create | Request::Join(_) | Request::Invited { .. } | Request::Open { .. } | Request::Unlock { .. } => {
                session.status = Status::Connecting;
                (session.error, session.locked) = (None, None);
                plan.wait = 1.0;
                (plan.join, plan.password) = match request {
                    Request::Join(code) => (Some(code.clone()), String::new()),
                    // No need to know the password.
                    Request::Invited { code, .. } => (Some(code.clone()), "beer".into()),
                    Request::Unlock { code, password } => (Some(code.clone()), password.0.clone()),
                    _ => (None, String::new()),
                };
                if let Request::Open { name, password } = request {
                    let usual = protocol::default_lobby_name(&settings.player_name);
                    plan.name = protocol::clean_lobby_name(name).unwrap_or(usual);
                    plan.password = password.0.clone();
                }
            }
            Request::SetReady(true) if session.status == Status::Between => picks(session, &mut plan),
            // Four of them in the first round, and results after a while.
            Request::Alone(setup, bots) => {
                let you = Player { car: settings.car, name: settings.player_name.clone(), playing: true, ready: true, ..bot(0, "") };
                let others = ["Inga Autobahn", "Gus", "Skip", "Miss Fortune", "Dale"].iter().enumerate().take(bots.count.into()).map(|(i, name)| Player { car: sim::CarKind::Police, playing: true, ..bot(i as u8 + 1, name) });
                (session.alone, session.status, plan.wait) = (true, Status::Playing, 14.0);
                session.room = Some(Room {
                    code: "KTRW".into(),
                    you: 0,
                    host: 0,
                    name: String::new(),
                    locked: false,
                    seats: setup.seats(),
                    setup: *setup,
                    players: std::iter::once(Player { bot: false, ..you }).chain(others).collect(),
                    green: None,
                    hear: default(),
                    counts: false,
                    night: None,
                    heist: setup.is_getaway().then_some(protocol::Heist { round: 0, of: bots.count + 1, robber: 0 }),
                    table: None,
                    poker: None,
                    slots: Vec::new(),
                    dj: None,
                    hole: None,
                    settled: vec![], closes: false,
                    bots: *bots,
                });
                session.house.chat = false;
                if setup.is_downhill() {
                    draws(session, 0, &mut plan, menu.automated);
                    continue;
                }
                game.robber = 0;
                game.begin(*setup, settings.car, false);
                game.line_up(0);
            }
            Request::Report(about, _) => session.reported.push(*about),
            Request::SetReady(ready) => me.into_iter().for_each(|p| p.ready = *ready),
            Request::SetColor(color) => me.into_iter().for_each(|p| p.color = *color),
            Request::SetCar(car) => me.into_iter().for_each(|p| p.car = *car),
            Request::SetSetup(setup) => {
                session.room.iter_mut().for_each(|r| (r.setup, r.seats) = (*setup, setup.seats()));
            }
            Request::Start if hill => {
                session.room.iter_mut().flat_map(|r| &mut r.players).for_each(|p| p.points = default());
                draws(session, 0, &mut plan, menu.automated);
            }
            Request::Start => {
                session.status = Status::Playing;
                // The walk through the menus ends it itself, however long it takes.
                plan.wait = if menu.automated { f32::INFINITY } else { 20.0 };
                if let Some(room) = &mut session.room {
                    if room.setup.is_party() {
                        let night = Night { event: 0, events: protocol::EVENTS as u8, plan: EVENING, stage: Stage::Playing };
                        room.players.iter_mut().for_each(|p| p.points = default());
                        (room.night, room.setup) = (Some(night), part(room.setup, 0, None));
                    }
                    room.players.iter_mut().for_each(|p| (p.playing, p.card) = (true, default()));
                    if room.setup.is_putt() {
                        room.green = Some(protocol::Green { hole: 0, since: sim::GO_TICK, until: u32::MAX });
                        plan.wait = 120.0;
                    }
                }
            }
            // The others come back after a while.
            Request::Back => {
                (session.status, session.card, plan.wait) = (Status::Lobby, None, 5.0);
                me.into_iter().for_each(|p| p.reading = false);
            }
            Request::Suggest(event) => me.into_iter().for_each(|p| p.suggests = *event),
            Request::Countdown(on) => (session.starts_in, plan.wait) = if *on { (Some(10.0), 10.0) } else { (None, 0.0) },
            Request::Remove(id) => session.room.iter_mut().for_each(|r| r.players.retain(|p| p.id != *id)),
            // Only the pages of it: there is nobody to look at.
            Request::Watch(on) => {
                (session.watching, session.waiting) = (*on, !*on);
                session.status = if *on { Status::Playing } else { Status::Lobby };
                me.into_iter().for_each(|p| p.watching = *on);
                plan.wait = 60.0;
            }
            Request::MakeHost(id) => session.room.iter_mut().for_each(|r| r.host = *id),
            Request::PickRule(which) => reveals(session, Some(*which), &mut plan),
            Request::CloseMeet => session.status = Status::Lobby,
            Request::Table(_) | Request::Poker(_) | Request::Slots(_) | Request::Song(_) | Request::Tip(_) => {}
            Request::GoOn(_) => me.into_iter().for_each(|p| p.card.eager = true),
            Request::Leave => *session = outside(session),
            Request::Knock(password) => {
                if password.0 == "beer" {
                    session.listing = outside(session).listing;
                } else {
                    session.listing.gate = protocol::Gate::Wrong;
                }
            }
            Request::Say(words) => say(session, you, words.text()),
            // Everybody else would see it.
            Request::Emote(_) => {}
            Request::SetHear(hear) => session.room.iter_mut().for_each(|r| r.hear = *hear),
            Request::SetBots(bots) => {
                if let Some(room) = &mut session.room {
                    room.bots = *bots;
                    room.players.retain(|p| !p.bot);
                    let free = (room.seats as usize).saturating_sub(room.players.len()).min(bots.count.into());
                    room.players.extend([bot(3, "Miss Fortune"), bot(4, "Gus"), bot(5, "Inga Autobahn")].into_iter().take(free));
                }
            }
        }
    }
    if let Some(room) = session.room.as_mut().filter(|r| r.hosted() && session.status == Status::Lobby) {
        if session.starts_in.is_some() {
            session.starts_in = Some(plan.wait.max(0.0));
            if plan.wait <= 0.0 {
                (session.starts_in, session.status, plan.wait) = (None, Status::Playing, 5.0);
            }
        } else if plan.wait <= 0.0 {
            for p in room.players.iter_mut().filter(|p| p.reading) {
                (p.reading, p.ready) = (false, p.id != room.you);
            }
        }
    }
    // Lobbies without a host start by themselves.
    if let Some(room) = &session.room
        && !room.hosted()
        && matches!(session.status, Status::Lobby | Status::Results)
    {
        if !room.players.iter().all(|p| p.ready) {
            session.starts_in = None;
        } else if session.starts_in.is_none() {
            (session.starts_in, plan.wait) = (Some(4.0), 4.0);
        } else if plan.wait > 0.0 {
            session.starts_in = Some(plan.wait);
        } else {
            (session.starts_in, session.status, plan.wait) = (None, Status::Playing, 3.0);
        }
    }
    // The pages of an evening turn by themselves.
    if session.status == Status::Between && plan.wait <= 0.0 {
        match session.room.as_ref().and_then(|r| r.night).map(|n| n.stage) {
            Some(Stage::Standings { .. }) => picks(session, &mut plan),
            Some(Stage::Picking { .. }) => reveals(session, None, &mut plan),
            Some(Stage::Reveal { silly, .. }) => {
                if let Some(room) = &mut session.room
                    && let Some(night) = &mut room.night
                {
                    night.stage = Stage::Playing;
                    room.setup = part(room.setup, night.event.into(), Some(silly));
                    room.players.iter_mut().for_each(|p| (p.playing, p.card, p.result) = (true, default(), None));
                }
                session.status = Status::Playing;
                plan.wait = if menu.automated { f32::INFINITY } else { 20.0 };
            }
            _ => {}
        }
    }
    if session.status == Status::Playing
        && was != Status::Playing
        && let Some(room) = &session.room
    {
        let me = room.players.iter().find(|p| p.id == room.you);
        let car = room.setup.silly.and_then(|s| s.car(room.you)).or(me.map(|p| p.car));
        game.begin(room.setup, car.unwrap_or(settings.car), false);
        game.onlooker = session.watching;
        game.world.set_twist(room.setup.silly.and_then(|s| s.twist(room.you)));
    }
    session.night_left = (session.status == Status::Between).then(|| plan.wait.clamp(0.0, 12.0));
    match session.status {
        Status::Connecting if plan.wait <= 0.0 => {
            if plan.join.as_deref() == Some("FULL") {
                *session = outside(session);
                session.error = Some("That lobby is full. Ask your friends for a new code.".into());
                return;
            }
            let lobby = listing().lobbies.into_iter().find(|l| plan.join.as_ref() == Some(&l.code));
            let locked = lobby.as_ref().map_or(plan.join.is_none() && !plan.password.is_empty(), |l| l.locked);
            if locked && plan.join.is_some() && plan.password != "beer" {
                *session = Session { locked: plan.join.take(), ..outside(session) };
                session.error = Some(protocol::Refusal::WrongPassword.text().into());
                return;
            }
            let permanent = lobby.as_ref().is_some_and(|l| l.permanent);
            let name = lobby.map_or(std::mem::take(&mut plan.name), |l| l.name);
            let name = if name.is_empty() { "Mika's lobby".into() } else { name };
            let you = if plan.join.is_some() { 2 } else { 0 };
            let mut players =
                vec![player(0, "Mika", true), player(1, "Bruno", true), player(2, "Jo", true)];
            players[you as usize].name = settings.player_name.clone();
            players[you as usize].ready = false;
            // The widest name there can be, to see that it fits.
            if you == 0 {
                players[1].name = "WWWWWWWWWWWWWWWW".into();
            } else if !permanent {
                players.push(Player { connected: false, ..player(3, "WWWWWWWWWWWWWWWW", false) });
            }
            if permanent {
                players.push(bot(3, "Miss Fortune"));
            }
            session.password = Some(protocol::Password(plan.password.clone())).filter(|p| !p.0.is_empty());
            session.house = protocol::House { reports: true, ..session.listing.house.clone() };
            let setup = session.house.setup(4821);
            session.room = Some(Room {
                code: plan.join.take().unwrap_or("KTRW".into()),
                you,
                host: if permanent { protocol::NOBODY } else { 0 },
                name,
                locked,
                seats: 4,
                setup: MatchSetup {
                    mode: setup.mode.into(),
                    road: sim::Road::from_index(setup.road),
                    seed: setup.seed,
                    density: setup.density as usize,
                    harm: sim::Harm::from_index(setup.damage),
                    weather: sim::Forecast::from_index(setup.weather),
                    contact: setup.contact,
                    balls: setup.balls,
                    carts: setup.carts,
                    evening: default(),
                    silly: None,
                    chase: setup.is_getaway(),
                    begins: setup.begins,
                    aim_line: setup.aim_line,
                },
                players,
                green: None,
                night: None,
                hear: default(),
                counts: false,
                heist: None,
                table: None,
                poker: None,
                slots: Vec::new(),
                dj: None,
                hole: None,
                settled: vec![], closes: false,
                bots: protocol::Bots { count: if permanent { 3 } else { 0 }, skill: protocol::Skill::Normal },
            });
            say(session, if you == 0 { 2 } else { 0 }, "Who brings the snacks?");
            say(session, 1, "I am so ready. This time I will not hit the ice cream van, I promise, whatever it plays.");
            let people = session.room.iter().flat_map(|r| &r.players).filter(|p| !p.bot && p.connected);
            session.signals = people.map(|p| (p.id, protocol::Signal::Good)).collect();
            session.status = Status::Lobby;
        }
        Status::Playing if plan.wait <= 0.0 || game.world.phase == Phase::Done && !(game.world.is_cut_up() && game.world.is_guided()) => {
            if session.room.as_ref().is_some_and(|r| r.night.is_some()) {
                return event_over(session, &mut plan, menu.automated);
            }
            if let Some(room) = &mut session.room {
                if !room.hosted() {
                    room.players.iter_mut().for_each(|p| p.ready = p.id != room.you);
                }
                if room.setup.is_putt() {
                    for (p, (strokes, seconds)) in room.players.iter_mut().zip(CARDS) {
                        let mut card = protocol::Card::default();
                        strokes.iter().for_each(|&n| card.write(n, n < 10, seconds * sim::TICK_RATE / 9));
                        p.card = card;
                        let (time, strokes) = (seconds as f32, card.total().into());
                        p.result = Some(PlayerResult { time, strokes, style_strokes: 0, score: time, points: 0, holed: true, won: None });
                    }
                    over(session);
                    return;
                }
                let mode = room.setup.mode;
                let won = (mode == Mode::Race).then(|| room.setup.road.legend());
                let results = [
                    result(mode, 81.4, 6, 1, true),
                    result(mode, 74.9, 9, 0, true).map(|r| PlayerResult { won, ..r }),
                    result(mode, 120.0, 7, 0, false),
                    result(mode, 88.2, 8, 0, true),
                    result(mode, 91.7, 9, 1, true),
                    result(mode, 102.3, 11, 0, true),
                ];
                let endless = room.setup.is_cut_up() || room.setup.is_getaway();
                for ((p, r), points) in room.players.iter_mut().zip(results).zip(if room.setup.is_getaway() { [341, 268, 0, 287, 0, 0] } else { [48_210, 112_640, 0, 73_905, 0, 0] }) {
                    p.result = if endless { r.map(|r| PlayerResult { points, won: None, ..r }) } else { r };
                }
            }
            over(session);
        }
        _ => {}
    }
}
