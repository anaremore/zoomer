//! Turns the player's requests into messages, and the server's messages into
//! a [`Session`]. Knows nothing about the engine, so tests can run it headless.

use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};

use protocol::{
    Enter, Finish, Hear, Hello, Look, MAX_SHUNNED, NOBODY, News, Notice, Password, Phase, Refusal, Shade, Share, Stage, ToClient, ToServer,
};
use identity::friends::{Code, shade};
use sim::{CarKind, Mode, Road, TICK_RATE, Vec3, World};

use super::{
    CHAT_KEPT, Left, Player, PlayerResult, Request, Room, Runner, Said, Session, Status,
    clock::Clock,
    link::{Event, Link, Pace},
    onlook,
    track::Track,
};
use crate::{
    epic::bobbles,
    feats,
    people::{self, Character},
    plate::{self, Plate},
    settings::{MatchSetup, Settings},
    shop::{self, Wear},
};

/// Keep sending for a moment after finishing, so others see where we ended up.
const SEND_AFTER_END: u32 = TICK_RATE / 2;
pub struct Client {
    link: Option<Link>,
    /// The address of the server.
    server: String,
    /// Code of the room we want to join.
    asked: Option<String>,
    token: Option<protocol::Token>,
    /// Password of a whole server, and its address.
    pass: Option<(String, Password)>,
    base: Instant,
    clock: Clock,
    /// A match ended while we were away, and the next one is on already. How good our best run in it was.
    pub missed: Option<u32>,
    /// The time of the server in our own game, if we are on that one.
    home: Option<Arc<Pace>>,
    you: u8,
    room: Option<protocol::Room>,
    /// Our driver as the server knows them.
    look: Look,
    tracks: HashMap<u8, Track>,
    playing: Option<Match>,
    /// Not yet in our world.
    news: VecDeque<News>,
    /// Counts our shoves and hits.
    mark: u16,
    /// We may have missed something about any vehicle.
    doubt: bool,
    /// Extra bits for `protocol::Car::flags`: horn and siren.
    pub signals: u8,
    /// Where our player looks, for `protocol::State::gaze`.
    pub gaze: (f32, f32),
    /// The computer drove for some of this match.
    pub helped: bool,
    updated: Option<Instant>,
    /// When the last message came.
    heard: Option<Instant>,
    /// What the others drive at the moment, and where that is.
    kinds: HashMap<u8, CarKind>,
    bodies: Vec<sim::Body>,
    driven: Vec<sim::Driven>,
    /// Those who repair or heave something.
    busy: Vec<sim::Walker>,
    /// Everybody who is alive and on foot.
    people: Vec<(u8, sim::Walker)>,
    /// Those that can be run into, and the step at which they were there.
    rivals: Vec<sim::Rival>,
    seen_at: f64,
    /// Whom we have blocked, as the server knows it.
    shunned: Vec<Shade>,
    /// What we have asked for in the lobby and not seen there yet, and when. It is shown at once.
    wishes: Vec<(Request, Instant)>,
    /// Our own finish is still on in slow motion. Nobody is taken away from that by the end of the match.
    pub finishing: bool,
    /// What the server said about the room since that end, and when the first of it came.
    held: (Vec<ToClient>, Option<Instant>),
}

/// No finish takes longer than this.
const PATIENCE: Duration = Duration::from_secs(14);

impl super::Online {
    /// The address of the server that our room is on, whatever the settings say by now.
    pub fn server(&self) -> &str {
        &self.0.server
    }
}

/// What is asked for in a lobby shows without the server's word for this long.
const HOPE: Duration = Duration::from_millis(1500);
/// The server answers every second. After this long without a word something is wrong.
const SILENCE: Duration = Duration::from_millis(2500);
/// Seconds that the host counts down.
const COUNTDOWN: f32 = 10.0;

/// Changes the room as the server will. Returns whether it was like that already.
fn grant(wish: &Request, room: &mut Room) -> bool {
    fn put<T: PartialEq>(now: &mut T, to: T) -> bool {
        let same = *now == to;
        *now = to;
        same
    }
    let you = room.you;
    if let Request::Remove(id) = wish {
        let before = room.players.len();
        room.players.retain(|p| p.id != *id);
        return room.players.len() == before;
    }
    let me = room.players.iter_mut().find(|p| p.id == you);
    match wish {
        Request::SetSetup(setup) => put(&mut room.setup, from_wire(&to_wire(setup).tidy())),
        Request::SetHear(hear) => put(&mut room.hear, *hear),
        Request::SetBots(bots) => put(&mut room.bots, *bots),
        Request::SetReady(ready) => me.is_none_or(|p| put(&mut p.ready, *ready)),
        Request::SetColor(color) => me.is_none_or(|p| put(&mut p.color, *color)),
        Request::Back => me.is_none_or(|p| put(&mut p.reading, false)),
        Request::Suggest(event) => me.is_none_or(|p| put(&mut p.suggests, *event)),
        // Already what the server says once it is picked, so nothing jumps back.
        Request::PickRule(_) => true,
        Request::Countdown(on) => put(&mut room.counts, *on),
        Request::MakeHost(id) => put(&mut room.host, *id),
        // What everybody drives there is up to the course, or was drawn.
        Request::SetCar(car) => room.setup.is_putt() || room.night.is_some_and(|n| n.is_downhill()) || me.is_none_or(|p| put(&mut p.car, *car)),
        _ => true,
    }
}

/// Says it to everybody when the host changes who hears voices, where they read what others say.
fn who_hears(room: &protocol::Room, session: &mut Session) {
    let text = match room.hear {
        Hear::Natural => "Now everyone hears everyone in a match, and those far away over the radio",
        Hear::All => "Now everyone hears everyone clearly in a match, wherever they are",
        Hear::Nearby => "Now only those nearby hear each other in a match. In Getaway all police hear each other and the robber",
        Hear::Off => "Now nobody hears anyone in a match",
    };
    // Somebody who goes through all of them says it once.
    let now = Instant::now();
    if session.chat.last().is_some_and(|l| l.from == NOBODY && now - l.at < Duration::from_secs(10)) {
        session.chat.pop();
    }
    let number = session.chat.last().map_or(0, |l| l.number);
    let host = room.players.iter().find(|p| p.id == room.host);
    let (name, color) = host.map_or(("Voices".into(), 0), |p| (p.name.clone(), p.color));
    session.chat.push(Said { number, from: NOBODY, name, color, text: text.into(), phrase: false, at: now });
}

/// Why the server won't have us. What it calls a room is a lobby for whoever plays.
fn said(why: Refusal) -> String {
    why.says().replace("room", "lobby")
}

/// What everybody but the host reads when a meet is over all of a sudden, and what became of their hands.
fn closed(you: u8, before: &protocol::Room, room: &protocol::Room) -> String {
    let host = room.players.iter().find(|p| p.id == room.host).map_or("The host", |p| &p.name);
    // Those that they saw end at the table are no news.
    let mine = |last: &[(u8, protocol::cards::Settled)], hand| last.contains(&(you, hand));
    let seen = |hand| before.table.as_ref().is_some_and(|t| mine(&t.last, hand)) || before.poker.as_ref().is_some_and(|t| mine(&t.last, hand));
    let hands: Vec<i32> = room.settled.iter().filter(|s| !before.settled.contains(s) && !seen(**s) && s.paid != 0).map(|s| s.paid).collect();
    let how = if hands.is_empty() { String::new() } else { format!(". {}", crate::lot::casino::table::ended(&hands)) };
    format!("{host} has closed the meet{how}")
}

/// The match our world belongs to. Lasts until everyone is back in the lobby.
struct Match {
    number: u32,
    /// Server time of step 0, in seconds.
    start: f64,
    deadline: Option<u32>,
    over: bool,
    /// The last step our world has made.
    seen: u32,
    finish: Option<(u32, Finish)>,
    /// What our world and the server have to tell each other.
    share: Share,
    /// Our place on the grid, and who else plays.
    slot: usize,
    others: Vec<u8>,
    /// Everyone's own car and color, by place on the grid.
    cars: Vec<(usize, CarKind, u8)>,
    /// Our world has been told that it isn't alone.
    guided: bool,
    /// We only watch.
    watches: bool,
    /// The others' balls as they were in the last frame.
    shown: Vec<(u8, Vec3, f32, bool)>,
}

impl Match {
    fn tick(&self, server_time: f64) -> f64 {
        (server_time - self.start) * TICK_RATE as f64
    }
}

/// As the server knows it.
pub fn to_wire(setup: &MatchSetup) -> protocol::Setup {
    protocol::Setup {
        mode: setup.kind(),
        road: setup.road.index(),
        seed: setup.seed,
        density: setup.density.min(protocol::SPACINGS.len() - 1) as u8,
        damage: setup.harm.index(),
        weather: setup.weather.index(),
        contact: setup.contact,
        balls: setup.balls,
        carts: setup.carts,
        evening: setup.evening,
        silly: setup.silly,
        begins: setup.begins,
        aim_line: setup.aim_line,
    }
}

/// As the menus and our world know it.
pub fn from_wire(setup: &protocol::Setup) -> MatchSetup {
    MatchSetup {
        mode: setup.mode.into(),
        road: Road::from_index(setup.road),
        seed: setup.seed,
        density: setup.density as usize,
        harm: sim::Harm::from_index(setup.damage),
        weather: sim::Forecast::from_index(setup.weather),
        contact: setup.contact,
        balls: setup.balls,
        carts: setup.carts,
        evening: setup.evening,
        silly: setup.silly,
        chase: setup.is_getaway(),
        begins: setup.begins,
        aim_line: setup.aim_line,
    }
}

/// Some bytes of a look, or as many of them as there are.
fn part(look: &Look, from: usize, count: usize) -> &[u8] {
    let rest = look.0.get(from..).unwrap_or_default();
    &rest[..count.min(rest.len())]
}

/// Where the part of a look begins that only some of the bobble heads need.
const EXTRA: usize = people::BYTES + plate::LENGTH + shop::BYTES;

/// What was bought from the shelves that came later. It is behind everything else, where older
/// versions of the game don't look: they only read a rival if there are enough bytes for one.
fn later(look: &Look) -> &[u8] {
    let rival = if look.0.len() > EXTRA + people::BYTES { people::BYTES } else { 0 };
    part(look, EXTRA + 1 + rival, shop::LATER)
}

fn wear_in(look: &Look) -> Wear {
    let first = part(look, people::BYTES + plate::LENGTH, shop::BYTES);
    // Whoever sends less has nothing after it either.
    Wear::from_bytes(&[first, later(look)].concat()).with_dyes(&look.1).tuned(look.2)
}

fn look(me: &Settings, car: CarKind) -> Look {
    let wear = me.outfit_in(car).wear;
    // First the driver and the license plate, always as long, and then what was bought.
    let mut look = [&me.driver.to_bytes()[..], me.plate.bytes(), wear.bytes().0].concat();
    // How often they cut up traffic, and how the last one looked who was beaten. Nobody gets to know
    // either of them from somebody who doesn't show it on the dashboard.
    let bobble = wear.bobble();
    let shows = |doll| bobble.is_some_and(|b| std::ptr::eq(b, doll));
    look.push(if shows(&bobbles::FLAG) { feats::squeeze(feats::cuts(me)) } else { 0 });
    if let Some(rival) = me.rival.filter(|_| shows(&bobbles::RIVAL)) {
        look.extend(rival.to_bytes());
    }
    look.extend(wear.bytes().1);
    let mut dyes = wear.dyes();
    me.driver.add_dyes(&mut dyes);
    Look(look, dyes, wear.tune())
}

impl Default for Client {
    fn default() -> Self {
        let base = Instant::now();
        Self {
            link: None,
            missed: None,
            server: String::new(),
            asked: None,
            token: None,
            pass: None,
            look: Look::default(),
            base,
            clock: Clock::new(base),
            home: None,
            you: 0,
            room: None,
            tracks: HashMap::new(),
            playing: None,
            news: VecDeque::new(),
            mark: 0,
            doubt: false,
            signals: 0,
            gaze: (0.0, 0.0),
            helped: false,
            updated: None,
            heard: None,
            kinds: HashMap::new(),
            bodies: Vec::new(),
            driven: Vec::new(),
            busy: Vec::new(),
            people: Vec::new(),
            rivals: Vec::new(),
            seen_at: 0.0,
            shunned: Vec::new(),
            wishes: Vec::new(),
            finishing: false,
            held: (Vec::new(), None),
        }
    }
}

impl Client {
    pub fn request(&mut self, request: &Request, me: &Settings, session: &mut Session) {
        session.error = None;
        if let Some(room) = session.room.as_mut().filter(|_| self.link.is_some())
            && !grant(request, room)
        {
            self.wishes.retain(|w| std::mem::discriminant(&w.0) != std::mem::discriminant(request));
            self.wishes.push((request.clone(), Instant::now()));
        }
        let enter = match request {
            Request::Create => Enter::Create { name: String::new(), password: Password::default() },
            Request::Open { name, password } => {
                Enter::Create { name: name.clone(), password: password.clone() }
            }
            Request::Invited { code, pass } => Enter::Invited { code: code.clone(), pass: *pass },
            Request::Join(code) | Request::Unlock { code, .. } => match protocol::clean_code(code) {
                Some(code) => {
                    let password = match request {
                        Request::Unlock { password, .. } => password.clone(),
                        _ => Password::default(),
                    };
                    Enter::Join { code, password }
                }
                None => {
                    session.error = Some("A lobby code has 5 letters and numbers.".into());
                    return;
                }
            },
            Request::Knock(password) => {
                self.pass = Some((me.server.clone(), password.clone()));
                return;
            }
            Request::Leave => {
                self.reset(session);
                return;
            }
            Request::SetReady(ready) => return self.send(ToServer::Ready(*ready)),
            Request::SetColor(color) => return self.send(ToServer::Color(*color)),
            Request::SetCar(car) => return self.send(ToServer::Car(car.index())),
            Request::SetSetup(setup) => {
                return self.send(ToServer::Setup(to_wire(setup)));
            }
            Request::Start => return self.send(ToServer::Start),
            Request::Back => {
                if session.card.is_some() {
                    self.back(session);
                }
                return self.send(ToServer::Back);
            }
            Request::Suggest(event) => return self.send(ToServer::Suggest(*event)),
            Request::Countdown(on) => return self.send(ToServer::Countdown(*on)),
            Request::Remove(id) => return self.send(ToServer::Remove(*id)),
            Request::Watch(on) => return self.send(ToServer::Watch(*on)),
            Request::MakeHost(id) => return self.send(ToServer::MakeHost(*id)),
            Request::Report(about, why) => {
                let there = session.room.as_ref().is_some_and(|r| r.players.iter().any(|p| p.id == *about));
                session.error = (!there).then(|| "They have left, so nothing was sent.".into());
                if !there {
                    return;
                }
                return self.send(ToServer::Complain { about: *about, why: *why });
            }
            Request::Say(say) => return self.send(ToServer::Say(say.clone())),
            Request::Emote(emote) => return self.send(ToServer::Emote(*emote)),
            Request::SetHear(hear) => return self.send(ToServer::Hear(*hear)),
            Request::PickRule(which) => return self.send(ToServer::PickRule(*which)),
            Request::CloseMeet => return self.send(ToServer::CloseMeet),
            Request::Table(wish) => return self.send(ToServer::Table(*wish)),
            Request::Poker(wish) => return self.send(ToServer::Poker(*wish)),
            Request::Slots(wish) => return self.send(ToServer::Slots(*wish)),
            Request::Song(song) => return self.send(ToServer::Song(*song)),
            Request::Tip(favor) => return self.send(ToServer::Tip(*favor)),
            Request::GoOn(hole) => return self.send(ToServer::GoOn(*hole)),
            Request::SetBots(bots) => return self.send(ToServer::Bots(*bots)),
            Request::Alone(..) => Enter::Create { name: String::new(), password: Password::default() },
        };
        self.reset(session);
        if let Enter::Create { password, .. } | Enter::Join { password, .. } = &enter {
            session.password = Some(password.clone()).filter(|p| !p.0.is_empty());
        }
        self.asked = if let Enter::Join { code, .. } = &enter { Some(code.clone()) } else { None };
        let hello = Hello {
            name: protocol::clean_name(&me.player_name),
            car: me.car.index(),
            look: look(me, me.car),
            password: self.password(&me.server).unwrap_or_default(),
            enter,
        };
        if let Request::Alone(setup, bots) = request {
            let pace = Arc::<Pace>::default();
            self.link = Some(Link::home(hello, to_wire(setup), *bots, pace.clone()));
            (self.home, session.alone) = (Some(pace), true);
        } else {
            self.link = Some(Link::open(&me.server, hello, self.base));
            self.server = me.server.clone();
        }
        session.status = Status::Connecting;
    }

    fn reset(&mut self, session: &mut Session) {
        if let Some(room) = session.room.as_ref().filter(|_| !session.alone) {
            session.left = Some(Left { server: std::mem::take(&mut self.server), code: room.code.clone(), name: room.name.clone() });
        }
        // Dropping the old link leaves its room.
        *self = Self { pass: self.pass.take(), ..Self::default() };
        *session = Session {
            error: session.error.take(),
            listing: std::mem::take(&mut session.listing),
            left: session.left.take(),
            ..Session::default()
        };
    }

    /// Keeps back the end of the match, and all that the server says about the room after it, until our own finish has been
    /// seen. Everything else goes on.
    fn wait_for_the_finish(&mut self, events: &mut Vec<Event>, now: Instant) {
        let starts = |m: &ToClient| matches!(m, ToClient::Room(r) if matches!(r.phase, Phase::Playing { .. }));
        let mut waits = self.finishing && self.playing.as_ref().is_some_and(|m| !m.watches);
        // A lost connection says everything anew, and the next match waits for nobody.
        waits &= events.iter().all(|e| matches!(e, Event::Message(..)));
        let (held, since) = &mut self.held;
        waits &= since.is_none_or(|at| now.saturating_duration_since(at) < PATIENCE);
        if waits {
            let mut rest = Vec::new();
            for event in events.drain(..) {
                match event {
                    Event::Message(m @ (ToClient::Results(_) | ToClient::Room(_)), at) if since.is_some() || !starts(&m) => {
                        waits &= !starts(&m);
                        since.get_or_insert(at);
                        held.push(m);
                    }
                    other => rest.push(other),
                }
            }
            *events = rest;
        }
        if !waits {
            *since = None;
            events.splice(0..0, held.drain(..).map(|m| Event::Message(m, now)));
        }
    }

    /// Done with the match and its results.
    fn back(&mut self, session: &mut Session) {
        // Party Night goes on by itself, so there is no lobby in between.
        let between = self.room.as_ref().is_some_and(|r| r.phase == Phase::Between);
        session.status = if between { Status::Between } else { Status::Lobby };
        session.card = None;
        self.playing = None;
        self.tracks.clear();
    }

    /// What the player said to get into this server.
    pub fn password(&self, server: &str) -> Option<Password> {
        self.pass.as_ref().filter(|p| p.0 == server).map(|p| p.1.clone())
    }

    pub fn forget_password(&mut self) {
        self.pass = None;
    }

    /// For when the program is about to exit.
    pub fn close(&mut self) {
        if let Some(link) = self.link.take() {
            link.close();
        }
    }

    /// The car that the others see us with. A round may have lent us another than our own.
    fn shows_in(&self, room: &protocol::Room, me: &Settings) -> CarKind {
        // One we have just changed to isn't in what the room says yet.
        let asked = self.wishes.iter().find_map(|w| if let Request::SetCar(car) = w.0 { Some(car) } else { None });
        match room.phase {
            Phase::Lobby => from_wire(&room.setup).car(me.car),
            _ => asked.unwrap_or(self.car()),
        }
    }

    /// Tells the others when our driver has changed clothes, plates or cars. Each car has its own things on.
    pub fn dress(&mut self, me: &Settings) {
        let Some(room) = &self.room else { return };
        let look = look(me, self.shows_in(room, me));
        // The number on the dashboard goes up all the time in a match. Others see it after it.
        let playing = matches!(room.phase, Phase::Playing { .. });
        let same = |from: usize, to: usize| part(&look, from, to - from) == part(&self.look, from, to - from);
        if look != self.look && !(playing && same(0, EXTRA) && later(&look) == later(&self.look) && look.1 == self.look.1 && look.2 == self.look.2 && look.0.len() == self.look.0.len()) {
            self.look = look.clone();
            self.send(ToServer::Look(look));
        }
    }

    pub fn shun(&mut self, blocked: &[Code]) {
        let Some(token) = self.token else { return };
        let mut list: Vec<Shade> = blocked.iter().map(|c| shade(&token, *c)).collect();
        list.truncate(MAX_SHUNNED);
        if list != self.shunned {
            self.shunned.clone_from(&list);
            self.send(ToServer::Shun(list));
        }
    }

    fn send(&self, message: ToServer) {
        if let Some(link) = &self.link {
            link.send(message);
        }
    }

    /// Takes in everything that has arrived. Returns the setup when a match
    /// starts and the world must be built anew.
    pub fn update(&mut self, now: Instant, session: &mut Session) -> Option<MatchSetup> {
        let dt = self.updated.replace(now).map_or(0.0, |t| (now - t).as_secs_f32());
        if self.wishes.iter().any(|w| w.1.elapsed() >= HOPE) {
            self.show_room(session);
        }
        let mut begin = None;
        let mut events: Vec<Event> = self.link.as_ref().map(Link::events).into_iter().flatten().collect();
        if let Some(at) = events.iter().rev().find_map(|e| if let Event::Message(_, at) = e { Some(*at) } else { None }) {
            self.heard = Some(at);
        }
        self.wait_for_the_finish(&mut events, now);
        for event in events {
            match event {
                Event::Welcome { you, token, room, house } => {
                    session.house = house;
                    self.you = you;
                    self.token = Some(token);
                    // Said again if there are any: it may have been lost.
                    self.shunned.clear();
                    // Changes made while we were away are sent again.
                    let me = room.players.iter().find(|p| p.id == you);
                    self.look = me.map(|p| p.look.clone()).unwrap_or_default();
                    session.reconnecting = false;
                    session.error = None;
                    session.signals.clear();
                    session.reported.clear();
                    self.heard = Some(now);
                    begin = self.enter(room, session).or(begin);
                    // Whatever was on its way is lost. The server now says how
                    // everything is.
                    self.link.iter().for_each(Link::forget);
                    if let Some(m) = &mut self.playing {
                        m.share.start_over();
                        self.doubt = true;
                    }
                    // The finish may have been lost with the old connection.
                    let me = self.me().is_some_and(|p| p.playing && p.result.is_none());
                    if let Some((_, finish)) = self.playing.as_ref().and_then(|m| m.finish)
                        && me
                    {
                        self.send(ToServer::Finish(finish));
                    }
                    let putted = self.playing.as_ref().zip(self.room.as_ref()).and_then(|(m, r)| m.share.unheard(r, you));
                    putted.into_iter().for_each(|p| self.send(ToServer::Putted(p)));
                }
                Event::Message(message, at) => match message {
                    ToClient::Pong { sent, server } => {
                        self.clock.sample(sent, server, at);
                    }
                    ToClient::Signals(all) => session.signals = all,
                    ToClient::Results(card) => {
                        session.status = Status::Results;
                        session.card = Some(self.shown(&card));
                        if let Some(m) = &mut self.playing {
                            m.over = true;
                        }
                    }
                    ToClient::Room(room) => {
                        // Their number can go to somebody else.
                        session.reported.retain(|id| room.players.iter().any(|p| p.id == *id));
                        begin = self.enter(room, session).or(begin);
                    }
                    ToClient::News(mut news) => {
                        if let Some(tick) = self.tick(at) {
                            let road = self.road();
                            for (id, state) in news.cars.drain(..) {
                                if let Some(track) = self.tracks.get_mut(&id) {
                                    track.push(state, tick, road);
                                }
                            }
                            self.news.push_back(news);
                        }
                    }
                    ToClient::Notice(Notice::Reported(about)) => session.reported.push(about),
                    ToClient::Notice(Notice::NoTip) => session.no_tip = true,
                    ToClient::Notice(notice) => {
                        session.error = Some(notice.text().into());
                        // It may have been one of these that can't be.
                        self.wishes.clear();
                        self.show_room(session);
                    }
                    ToClient::Closed(_) => {}
                    ToClient::Emote { from, emote } => session.emoted.push((from, emote)),
                    ToClient::Chat(line) => {
                        // After a lost connection the server repeats the last lines.
                        let last = session.chat.last().map(|l| l.number);
                        if last.is_none_or(|n| line.number.wrapping_sub(n) as i32 > 0) {
                            if session.chat.len() >= CHAT_KEPT {
                                session.chat.remove(0);
                            }
                            session.chat.push(Said {
                                number: line.number,
                                from: line.from,
                                text: line.say.text().into(),
                                phrase: matches!(line.say, protocol::Say::Phrase(_)),
                                name: line.name,
                                color: line.color,
                                at,
                            });
                        }
                    }
                },
                Event::Lost => {
                    session.reconnecting = true;
                    session.error = Some("Connection lost. Reconnecting...".into());
                }
                Event::Ended(reason) => {
                    bevy::log::warn!("the game went on without a server: {reason}");
                    session.error = Some(reason);
                    self.reset(session);
                    return None;
                }
                Event::Refused(why) => {
                    bevy::log::warn!("the server ended it: {why:?}");
                    session.error = Some(said(why));
                    let asked = self.asked.take();
                    self.reset(session);
                    if matches!(why, Refusal::LetGo | Refusal::NoEntry | Refusal::Banned | Refusal::BannedFor { .. }) {
                        session.left = None;
                    }
                    if why == Refusal::ServerLocked {
                        self.pass = None;
                    }
                    if matches!(why, Refusal::NeedsPassword | Refusal::WrongPassword | Refusal::TooManyGuesses) {
                        session.locked = asked;
                    }
                    return None;
                }
            }
        }
        let quiet = self.heard.is_some_and(|at| now.saturating_duration_since(at) > SILENCE);
        session.silent = quiet && self.home.is_none() && !session.reconnecting;

        self.bodies.clear();
        self.driven.clear();
        self.busy.clear();
        self.people.clear();
        self.rivals.clear();
        self.seen_at = 0.0;
        session.remotes.clear();
        session.runners.clear();
        session.time_left = None;
        // Never during a match, when the clock may only change gradually.
        let starts = self.room.as_ref().and_then(|r| r.starts);
        let starts_in = starts.and_then(|at| {
            Some((at as f64 / 1e6 - self.clock.server_time(now, false)?).max(0.0) as f32)
        });
        // Before the server's word on it, all of them are left.
        let counts = session.room.as_ref().is_some_and(|r| r.counts);
        session.starts_in = counts.then(|| starts_in.unwrap_or(COUNTDOWN));
        let until = self.room.as_ref().and_then(|r| match r.night?.stage {
            Stage::Standings { until } | Stage::Picking { until, .. } | Stage::Reveal { until, .. } => Some(until),
            Stage::Playing | Stage::Over => None,
        });
        let time = match &self.home {
            Some(home) => Some(home.at(now)),
            None => until.and_then(|_| self.clock.server_time(now, false)),
        };
        session.night_left = until.and_then(|at| Some((at as f64 / 1e6 - time?).max(0.0) as f32));
        if self.playing.as_ref().is_none_or(|m| m.over) {
            return begin;
        }
        let Some(tick) = self.tick(now) else { return begin };
        if let Some(m) = &self.playing {
            let left = |d: u32| ((d as f64 - tick) / TICK_RATE as f64).max(0.0) as f32;
            session.time_left = m.deadline.map(left);
        }
        self.seen_at = tick;
        let road = self.road();
        if let Some(room) = &self.room {
            let watches = self.playing.as_ref().is_some_and(|m| m.watches);
            for p in room.players.iter().filter(|p| p.playing && p.id != self.you && !(watches && p.has_left())) {
                let Some(track) = self.tracks.get_mut(&p.id) else { continue };
                let finished = p.result.is_some_and(|r| r.holed);
                let Some(mut remote) = track.at(tick, dt, road, finished) else { continue };
                if room.setup.is_cut_up() {
                    let (points, going) = track.run();
                    session.runners.push(Runner { id: p.id, s: remote.car.s, points, going: going && p.connected });
                    if track.is_cleared(tick) {
                        continue;
                    }
                }
                let own = CarKind::from_index(p.car);
                (remote.id, remote.slot) = (p.id, p.slot);
                remote.kind = self.kinds.get(&p.id).copied().unwrap_or(own);
                let ball = self.playing.iter().flat_map(|m| &m.shown).find(|b| b.0 == p.id);
                if let Some(&(_, place, speed, hits)) = ball {
                    (remote.ball, remote.ball_speed, remote.hits) = (place, speed, hits);
                }
                self.busy.extend(remote.foot.filter(|w| w.fixing));
                if matches!(remote.life, sim::Life::Alive) {
                    self.people.extend(remote.foot.filter(|w| !matches!(w.act, sim::Act::Riding(_))).map(|w| (p.id, w)));
                }
                if remote.foot.is_none() {
                    let certain = !finished && !remote.crashed && Share::is_certain(track.age(tick));
                    let car = remote.sits_in();
                    self.bodies.push(car.body());
                    let solid = certain && self.playing.as_ref().is_some_and(|m| m.share.is_solid(p.slot));
                    self.rivals.push(sim::Rival { id: p.id, body: car.body(), kind: remote.kind, lean: remote.lean, late: track.age(tick) as f32 * sim::DT, solid });
                    let seat = self.playing.as_ref().is_some_and(|m| m.share.has_seat(p.slot));
                    self.driven.push(sim::Driven { vehicle: remote.ride, slot: p.slot, body: car.body(), seat });
                }
                session.remotes.push(remote);
            }
        }
        begin
    }

    /// Whoever plays alone can stop the time.
    pub fn pause(&self, on: bool) {
        if let Some(home) = &self.home {
            home.pause(on);
        }
    }

    /// Somebody of the police calls for spikes.
    pub fn spikes(&self) {
        self.send(ToServer::Spikes);
    }

    /// Who the robber is, in a round of Getaway.
    pub fn robber(&self) -> Option<u8> {
        Some(self.room.as_ref()?.heist?.robber)
    }

    /// Room code and secret token, which open the voice connection.
    pub fn place(&self) -> Option<(String, protocol::Token)> {
        // Nobody else is there or could come.
        if self.home.is_some() {
            return None;
        }
        Some((self.room.as_ref()?.code.clone(), self.token?))
    }

    fn road(&self) -> Road {
        self.room.as_ref().map_or(Road::default(), |r| Road::from_index(r.setup.road))
    }

    /// Our place on the start grid.
    pub fn slot(&self) -> usize {
        self.playing.as_ref().map_or(0, |m| m.slot)
    }

    /// Our ball and car, and those of the others, in their places on the tees of mini golf.
    pub fn line_up(&self, world: &mut World) {
        if let Some(room) = &self.room {
            Share::line_up(room, self.you, world);
        }
    }

    /// Who we are in the room, by number.
    pub fn you(&self) -> u8 {
        self.you
    }

    fn me(&self) -> Option<&protocol::Player> {
        self.room.as_ref()?.players.iter().find(|p| p.id == self.you)
    }

    /// Whether we see the match without being in it.
    pub fn watches(&self) -> bool {
        self.playing.as_ref().is_some_and(|m| m.watches)
    }

    pub fn best(&self) -> u32 {
        self.me().map_or(0, |p| p.best)
    }

    /// The car we are driving in this match.
    pub fn car(&self) -> CarKind {
        self.me().map_or(CarKind::default(), |p| CarKind::from_index(p.car))
    }

    /// What that is on, as the server and everybody else have it.
    pub fn tires(&self) -> sim::Tires {
        self.me().map_or(sim::Tires::Street, |p| p.look.2.tires())
    }

    /// Shows the room as the server has it, but for what we have asked for a moment ago.
    fn show_room(&mut self, session: &mut Session) {
        let Some(room) = &self.room else { return };
        let mut room = self.shown(room);
        self.wishes.retain(|(wish, at)| at.elapsed() < HOPE && !grant(wish, &mut room));
        session.room = Some(room);
    }

    /// A room as the menus know it.
    fn shown(&self, room: &protocol::Room) -> Room {
        let (setup, road) = (from_wire(&room.setup), Road::from_index(room.setup.road));
        Room {
            code: room.code.clone(),
            name: room.name.clone(),
            locked: room.locked,
            seats: room.seats,
            you: self.you,
            host: room.host,
            hear: room.hear,
            bots: room.bots,
            counts: room.starts.is_some(),
            heist: room.heist,
            table: room.table.clone(),
            poker: room.poker.clone(),
            slots: room.slots.clone(),
            dj: room.dj.clone(),
            hole: room.hole,
            settled: room.settled.clone(),
            closes: room.closes,
            setup,
            green: room.green,
            night: room.night,
            players: room
                .players
                .iter()
                .map(|p| Player {
                    id: p.id,
                    who: p.who.map(identity::friends::Code),
                    name: p.name.clone(),
                    color: p.color,
                    car: CarKind::from_index(p.car),
                    driver: Character::from_bytes(&p.look.0).with_dyes(&p.look.1),
                    plate: Plate::from_bytes(part(&p.look, people::BYTES, plate::LENGTH)),
                    wear: wear_in(&p.look),
                    cuts: part(&p.look, EXTRA, 1).first().map_or(0, |n| feats::unsqueeze(*n)),
                    rival: Some(part(&p.look, EXTRA + 1, people::BYTES)).filter(|b| b.len() == people::BYTES).map(Character::from_bytes),
                    bot: p.bot,
                    ready: p.ready,
                    connected: p.connected,
                    away: p.away,
                    reading: p.reading,
                    suggests: p.suggests,
                    deaths: p.deaths,
                    playing: p.playing,
                    watching: p.watching,
                    wins: p.wins,
                    card: p.card,
                    best: p.best,
                    points: p.points,
                    result: p.result.map(|r| PlayerResult {
                        time: r.seconds(),
                        strokes: r.finish.strokes as u32,
                        style_strokes: r.finish.style_strokes as u32,
                        score: r.total(road),
                        points: r.points,
                        holed: r.holed,
                        won: r.won.map(CarKind::from_index),
                    }),
                })
                .collect(),
        }
    }

    fn enter(&mut self, room: protocol::Room, session: &mut Session) -> Option<MatchSetup> {
        let (setup, phase) = (from_wire(&room.setup), room.phase);
        let best = self.best();
        if self.room.as_ref().is_some_and(|old| old.code == room.code && old.hear != room.hear) {
            who_hears(&room, session);
        }
        let met = |old: &protocol::Room| old.code == room.code && old.setup.is_meet() && matches!(old.phase, Phase::Playing { .. });
        if let Some(old) = self.room.as_ref().filter(|old| met(old) && phase == Phase::Lobby && room.host != self.you) {
            session.error = Some(closed(self.you, old, &room));
        }
        self.room = Some(room);
        self.show_room(session);
        let in_match = self.me().is_some_and(|p| p.playing);
        let watches = !in_match && self.me().is_some_and(|p| p.watching);
        (session.waiting, session.watching) = (false, watches && matches!(phase, Phase::Playing { .. }));
        match phase {
            // As long as the results are up, it goes on behind them.
            Phase::Lobby | Phase::Results | Phase::Between => {
                if session.card.is_none() || !self.me().is_some_and(|p| p.reading) {
                    self.back(session);
                }
                None
            }
            Phase::Playing { number, start, deadline } if in_match || watches => {
                session.status = Status::Playing;
                session.card = None;
                if let Some(m) = self.playing.as_mut().filter(|m| m.number == number && m.watches == watches) {
                    m.deadline = deadline;
                    if setup.is_meet() {
                        self.newcomers();
                    }
                    return None;
                }
                self.missed = self.playing.as_ref().filter(|m| m.number != number).map(|_| best);
                self.tracks.clear();
                self.kinds.clear();
                self.news.clear();
                let playing = self.room.iter().flat_map(|r| &r.players).filter(|p| p.playing);
                let players: Vec<(u8, usize, CarKind)> =
                    playing.map(|p| (p.id, p.slot.into(), CarKind::from_index(p.car))).collect();
                let row = self.room.as_ref().filter(|r| r.setup.is_putt()).map(|r| (r.setup.row(players.len()), r.setup.holes().0));
                for &(id, slot, kind) in &players {
                    let usual = if setup.is_getaway() { sim::chase::grid(slot) } else if setup.is_meet() { sim::meet::grid(slot) } else { setup.road.grid(slot) };
                    let place = row.map_or(usual, |(r, first)| r.car(first, slot));
                    let track = if setup.is_cut_up() { Track::rolling(kind, slot) } else { Track::waiting(kind, place) };
                    self.tracks.insert(id, track);
                }
                // Whoever watches has no place of their own, and takes one that nobody drives from.
                let here = |slot: usize| self.room.iter().flat_map(|r| &r.players).any(|p| p.playing && !p.has_left() && usize::from(p.slot) == slot);
                let free = (0..sim::PLAYERS).find(|slot| !here(*slot)).unwrap_or(0);
                let playing = self.room.iter().flat_map(|r| &r.players).filter(|p| p.playing);
                let cars = playing.map(|p| (p.slot.into(), CarKind::from_index(p.car), p.color)).collect();
                self.playing = Some(Match {
                    cars,
                    number,
                    start: start as f64 / 1e6,
                    deadline,
                    over: false,
                    seen: 0,
                    finish: None,
                    share: Share::default(),
                    slot: players.iter().find(|p| p.0 == self.you).map_or(free, |p| p.1),
                    others: players.iter().map(|p| p.0).filter(|&id| id != self.you).collect(),
                    guided: false,
                    watches,
                    shown: Vec::new(),
                });
                Some(setup)
            }
            Phase::Playing { .. } => {
                self.back(session);
                session.waiting = true;
                None
            }
        }
    }

    /// People come and go at a meet while it lasts.
    fn newcomers(&mut self) {
        let (Some(room), Some(m)) = (&self.room, &mut self.playing) else { return };
        let here: Vec<_> = room.players.iter().filter(|p| p.playing && !p.has_left()).collect();
        // Whoever comes back later under the same number begins anew.
        self.tracks.retain(|id, _| here.iter().any(|p| p.id == *id));
        self.kinds.retain(|id, _| here.iter().any(|p| p.id == *id));
        for p in &here {
            let kind = CarKind::from_index(p.car);
            self.tracks.entry(p.id).or_insert_with(|| Track::waiting(kind, sim::meet::grid(p.slot.into())));
        }
        let cars = here.iter().map(|p| (p.slot.into(), CarKind::from_index(p.car), p.color)).collect();
        if m.cars != cars {
            m.cars = cars;
            m.others = here.iter().map(|p| p.id).filter(|&id| id != self.you).collect();
            // Our world has to hear about them.
            m.guided = false;
        }
    }

    /// Whether whoever comes late just drives in, wherever the clock is.
    pub fn is_meet(&self) -> bool {
        self.room.as_ref().is_some_and(|r| r.setup.is_meet())
    }

    /// The step of the match everyone is at. None outside a match.
    pub fn tick(&mut self, now: Instant) -> Option<f64> {
        let m = self.playing.as_ref()?;
        let time = match &self.home {
            Some(home) => home.at(now),
            None => self.clock.server_time(now, true).unwrap_or(m.start),
        };
        Some(m.tick(time).max(0.0))
    }

    /// Whether a world at this step can be the one of the running match.
    pub fn owns(&self, tick: u32) -> bool {
        self.playing.as_ref().is_some_and(|m| !m.over && tick >= m.seen)
    }

    /// Whether driving still counts: false once time is up or all are done.
    pub fn in_play(&self, tick: u32) -> bool {
        self.playing.as_ref().is_some_and(|m| !m.over && !m.watches && m.deadline.is_none_or(|d| tick < d))
    }

    /// Brings what the server has said into our world. Call before stepping it.
    pub fn settle(&mut self, world: &mut World, events: &mut Vec<sim::Event>) {
        // The server counts deaths, and knows best.
        let deaths = self.me().map_or(0, |p| p.deaths);
        let Some(m) = &mut self.playing else { return };
        if !m.guided {
            m.guided = true;
            let golf = world.mode == Mode::Golf;
            world.guide(if golf { &m.others } else { &[] });
            for &(slot, car, color) in &m.cars {
                world.set_player(slot, car, color as u32 + 1);
            }
            if let Some(room) = &self.room {
                Share::line_up(room, self.you, world);
            }
        }
        // They count from the very start of the road, and may be read twice.
        let base = world.base() as f32;
        world.cars.clone_from(&self.bodies);
        // Whoever is a lap ahead on the oval is still right beside us.
        let (road, here) = (world.road, world.car.s);
        world.cars.iter_mut().for_each(|b| (b.x, b.s) = road.near(b.x, b.s - base, here));
        world.heavers.clear();
        world.heavers.extend(self.busy.iter().map(|w| sim::Walker { s: w.s - base, ..*w }));
        // Nobody is punched where cars don't touch either, or while they play in the casino.
        let touch = |id: u8| self.room.as_ref().is_some_and(|r| r.setup.contact && !r.is_seated(id));
        world.people.clear();
        world.people.extend(self.people.iter().filter(|(id, _)| touch(*id)).map(|(id, w)| {
            let (x, s) = road.near(w.x, w.s - base, here);
            (*id, sim::Walker { x, s, ..*w })
        }));
        world.driven.clone_from(&self.driven);
        world.driven.iter_mut().for_each(|d| (d.body.x, d.body.s) = road.near(d.body.x, d.body.s - base, here));
        let mut rivals = self.rivals.clone();
        rivals.iter_mut().for_each(|r| r.body.s -= base);
        world.see_rivals(self.seen_at, &rivals);
        world.be_dead(deaths, events);
        if std::mem::take(&mut self.doubt) {
            world.doubt();
        }
        world.patience = ((0.4 + 2.0 * self.clock.ping_ms() / 1000.0) * TICK_RATE as f32) as u32;
        // The balls of those who are done are gone.
        let players = self.room.as_ref().map_or(&[][..], |r| &r.players);
        if let Some(room) = &self.room {
            m.share.follow(room, self.you, world);
            if m.watches {
                onlook::next_hole(world, room, self.you);
            }
        }
        world.guests.retain(|g| players.iter().any(|p| p.id == g.id && p.playing && p.result.is_none()));
        while let Some(news) = self.news.front() {
            if !m.share.settle(news, self.you, world) {
                break;
            }
            self.news.pop_front();
        }
        for (&id, track) in &self.tracks {
            // Nobody gets out on the endless highway, where these are other numbers.
            let vehicle = track.ride().filter(|_| !world.is_cut_up()).and_then(|r| world.traffic.vehicles.get(r as usize));
            if let Some(v) = vehicle {
                self.kinds.insert(id, v.kind.car());
            }
        }
        let speed = |v: Vec3| v.s.hypot(v.x).hypot(v.y);
        m.shown = world.guests.iter().map(|g| (g.id, g.shown(), speed(g.ball.vel), g.hits)).collect();
    }

    /// Call after every step of the world.
    pub fn stepped(&mut self, world: &mut World, events: &[sim::Event]) {
        let counts = self.in_play(world.tick);
        if let Some(m) = &mut self.playing {
            m.seen = world.tick;
            if m.watches {
                onlook::stand_aside(world);
                return;
            }
            m.share.motion.step(&world.car, world.road);
            m.share.motion.gaze = protocol::Gaze::of(self.gaze);
        }
        let (Some(link), Some(m)) = (&self.link, &mut self.playing) else { return };
        if !counts && !Share::is_last(world, m.deadline) {
            return;
        }
        let hit = events.iter().any(|e| matches!(e, sim::Event::Hit(_)));
        m.share.ball_news |= events.iter().any(|e| matches!(e, sim::Event::BallTraffic(_)));
        let done = events.iter().any(|e| matches!(e, sim::Event::Holed | sim::Event::Sunk(..) | sim::Event::RoundOver | sim::Event::Finished));
        let ended = m.finish.is_some_and(|(tick, _)| world.tick > tick + SEND_AFTER_END);
        if !ended && let Some(play) = m.share.play(world, &mut self.mark, self.signals, hit || done, m.deadline) {
            link.play(play);
        }
        if let Some(putted) = m.share.putted(world, events, self.helped) {
            link.send(ToServer::Putted(putted));
        }
        // In mini golf the card says it all.
        if done && world.putt.is_none() {
            let finish = Finish {
                ticks: world.played,
                strokes: world.strokes as u16,
                style_strokes: world.style_strokes() as u8,
                helped: self.helped,
            };
            m.finish = Some((world.tick, finish));
            link.send(ToServer::Finish(finish));
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::prelude::*;

    use super::*;
    use crate::{Game, input, net::{Online, auto::Auto, receive}, scene, settings::Screen, signals::Signals};

    /// The server keeps the bots as bytes. Whenever ours get longer, theirs have to follow.
    #[test]
    fn the_bots_wear_what_they_were_given() {
        for look in server::looks_of_bots() {
            assert_eq!(look.0.len(), EXTRA);
            assert_eq!(Character::from_bytes(&look.0).to_bytes(), look.0[..people::BYTES]);
            assert_eq!(&Plate::from_bytes(part(&look, people::BYTES, plate::LENGTH)).bytes()[..], part(&look, people::BYTES, plate::LENGTH));
            assert_eq!(wear_in(&look).bytes().0, part(&look, EXTRA - shop::BYTES, shop::BYTES));
        }
    }

    /// A mixed color goes to the others, and one that isn't on or isn't theirs stays at home.
    #[test]
    fn others_see_mixed_colors() {
        let mut me = Settings { bought: vec!["color_wheel".into()], ..default() };
        let mut outfit = me.outfit();
        outfit.wear.mix(0x409AA4);
        outfit.driver.dye(people::Slot::Gloves, 0, 0xAF6BBA);
        me.set_outfit(outfit);
        let sent = look(&me, me.car);
        assert_eq!(sent.clone().tidy(), sent, "the server changes what is allowed");
        assert!(sent.is_valid() && wear_in(&sent) == outfit.wear && Character::from_bytes(&sent.0).with_dyes(&sent.1) == outfit.driver);
        outfit.take_off(shop::find("color_wheel").unwrap());
        me.set_outfit(outfit);
        assert_eq!(look(&me, me.car).1.0.len(), 1);
    }

    /// What was earned in an event counts, even if we were away when it ended and come back into the next one.
    #[test]
    fn an_event_that_ended_without_us_is_paid() {
        let setup = MatchSetup { mode: Mode::Race, ..default() };
        let me = protocol::Player {
            id: 1, who: None, name: "Robin".into(), color: 0, car: 0, look: default(), ready: true, connected: true, away: false, reading: false,
            suggests: None, playing: true, watching: false, wins: 0, slot: 0, bot: false, deaths: 0, card: default(), best: 0, points: default(), result: None,
        };
        let room = |number: u32| protocol::Room {
            code: "KTRW".into(), name: String::new(), locked: false, host: 1, setup: to_wire(&setup), phase: Phase::Playing { number, start: 0, deadline: None },
            players: vec![me.clone()], hear: default(), seats: 4, bots: default(), starts: None, green: None, heist: None, night: None, table: None, poker: None, hole: None, settled: vec![], closes: default(), slots: default(), dj: default(),
        };
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .insert_state(Screen::Playing)
            .insert_resource(Game::new(default(), default(), false))
            .insert_resource(input::Controls::new(false))
            .init_resource::<Settings>()
            .init_resource::<Signals>()
            .init_resource::<Auto>()
            .init_resource::<Session>()
            .init_resource::<Online>()
            .init_resource::<crate::friends::Friends>()
            .init_resource::<scene::Ahead>()
            .init_resource::<Time<Real>>()
            .add_message::<Request>()
            .add_systems(Update, receive);
        let mut paid = Vec::new();
        // The same event says more than once how it stands.
        for number in [1, 1, 2] {
            app.world_mut().resource_scope(|world, mut online: Mut<Online>| {
                let mut session = world.resource_mut::<Session>();
                online.0.you = 1;
                online.1 = online.0.enter(room(number), &mut session);
            });
            app.update();
            paid.push(app.world().resource::<Settings>().style_points);
            app.world_mut().resource_mut::<Game>().world.style = 240.0;
        }
        assert_eq!(paid, [0, 0, 240]);
    }
}
