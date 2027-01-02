//! Rooms and the rules for who may do what. No sockets and no clock: time
//! comes in as microseconds, so tests can play through hours in an instant.

mod cards;
mod chase;
mod cutup;
mod lot;
mod night;
mod poker;
mod slots;
mod dj;
mod putt;

use std::{
    collections::{HashMap, VecDeque},
    net::IpAddr,
    sync::{Arc, mpsc::Sender},
};

use protocol::{
    Act, Bots, Bump, Emote, Skill, MAX_BOTS, BOOSTING, House, Body, CODE_ALPHABET, CODE_LENGTH, COLORS, CRASHED, Car, Enter, Event, Finish, Gate, Green, Greeting, HORN,
    Hear, Hello, Hit, Line, Lobbies, Lobby, Look, MAX_LISTED, Mode, NOBODY, Notice,
    Password, Phase, Play, Player, Refusal, Report, Room, SIREN, Say, Score,
    Listen, NoWay, Setup, Shade, Signal, Spoken, Spot, State, ToServer, Token, Way, Who, Why, clean_code, clean_name,
};
use subtle::ConstantTimeEq;
use sim::{COURSE_LENGTH, CarKind, GO_TICK, Harm, Part, TICK_RATE, WORST};

use identity::{Id, boards::{Card as NameCard, Shown}, friends::{Code, shade}};

use crate::{
    bots::{self, Hired},
    Config, Preset,
    boards::{Played, Tray, is_possible},
    contact::{Contact, Delay, Ruling},
    limits::network,
    lives::{Life, Lives, is_deadly},
    signal::Answers,
    voice::Voicebox,
    outbox::{CHAT_KEPT, Outbox},
    pages::{Here, Lobby as Seen},
    reports::{self, MODES, Muted, Person, Reports},
    traffic::{News, Traffic},
};

/// Between pressing start and the introduction, so everyone hears about it first.
const LEAD: u64 = 1_000_000;
/// As long as the introduction and the countdown take, in microseconds, and a little more.
const BEFORE_GO: u64 = GO_TICK as u64 * 1_000_000 / TICK_RATE as u64 + 100_000;
/// How long to wait for finishes sent just before the time limit.
const GRACE_TICKS: u32 = 2 * TICK_RATE;
/// Bots may go on for this long once all people are done, in a race and in golf.
const BOTS_WAIT: [u32; 2] = [20 * TICK_RATE, 30 * TICK_RATE];
/// How far ahead of the server's clock a player may be.
const EARLY_TICKS: u32 = TICK_RATE / 2;
/// Whoever was pushed by another player this many steps ago can survive anything: their game
/// says so too, for a little less long. See `sim::SHELTER`.
const PUSHED: u32 = (sim::SHELTER * TICK_RATE as f32) as u32 + TICK_RATE / 2;
/// Impossible positions in one match before the player is thrown out.
const MAX_STRIKES: u32 = 40;
/// How far back and ahead anything gets, in centimeters. Whoever stands at the very end is pushed a little past
/// it by rounding and by others, and is no cheat for that.
const ROAD: std::ops::RangeInclusive<i32> = -265_00..=3501_00;

// Limits in cm and cm/s, a little above what the game can do.
const SPARE_SPEED: i64 = 4_00;
const MAX_BALL_SPEED: i64 = 230_00;
/// Sent flying, or thrown out of the fastest car.
const MAX_FOOT_SPEED: i64 = 45_00;
const MAX_CAR_SPEED: i64 = 110_00;
/// A ghost can be this far from where we have the vehicle it rides on, in meters.
const GOES_BY: f32 = 35.0;
/// The fastest that anything goes that it can ride on without us knowing where, in cm/s.
const STRAYS: i64 = 40_00;
/// Whatever pushes somebody along is no further from them than this. It touches them, but not everybody sees it in the
/// same place.
const TOUCHES: f32 = 2.5;
/// Nobody knows to the centimeter where somebody stands: this much further than they
/// can reach is still beside it, in meters.
const ARM: f32 = 0.8;
/// Hits on others' balls older than this are ignored.
const TOO_LATE: u32 = 3 * TICK_RATE;
/// Traffic no longer watches out for players we haven't heard from for this long.
const SILENT: u32 = 2 * TICK_RATE;
/// For a shove we work out where the vehicle got to since then, step by step. This much time each of those steps
/// counts for, and this much can be used at once, in microseconds: 20,000 steps a second, twice what playing takes.
const REPLAY_STEP: u64 = 50;
const REPLAY_BURST: u64 = 1_000_000;
/// How often somebody may say something on average, and how often in a row.
const CHAT_EVERY: u64 = 1_500_000;
/// How soon a room is sent again when somebody changes their mind about something.
const ROOM_EVERY: u64 = 100_000;
const CHAT_BURST: u64 = 5;
/// The same for whatever else everyone gets to see.
const ASK_EVERY: u64 = 500_000;
const ASK_BURST: u64 = 10;
/// Between the host's countdown and the match.
const COUNTDOWN: u64 = 10_000_000;
/// Without a connection for this long, others go on without them.
const MISSED: u64 = 5_000_000;
/// Whoever was removed can't come back for this long.
const BARRED: u64 = 30 * 60 * 1_000_000;
/// So many of them are remembered in a lobby.
const MOST_BARRED: usize = 32;
/// The wins of so many who left are remembered in a lobby.
const MOST_WINS: usize = 32;
/// The same for waving and dancing.
const EMOTE_EVERY: u64 = 700_000;
const EMOTE_BURST: u64 = 4;
/// How often it is looked at how good the connections are.
const WEIGHED: u64 = 1_000_000;
/// Whoever runs the server writes under this name, so nobody else has it.
pub const SERVER: &str = "Server";

/// One player's place in a room. `connection` tells an old, half-dead
/// connection apart from the one that replaced it.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub code: String,
    pub player: u8,
    connection: u64,
}

struct Seat {
    id: u8,
    name: String,
    color: u8,
    car: CarKind,
    look: Look,
    ready: bool,
    playing: bool,
    /// Sees the match that is running without being in it.
    watching: bool,
    /// Matches won in this lobby.
    wins: u8,
    /// Of Party Night.
    points: [u8; protocol::EVENTS],
    /// Whom they have blocked, and who of those is here.
    shuns: Vec<Shade>,
    shunned: Vec<u8>,
    /// Whom they have reported.
    told: Vec<u8>,
    /// Still looks at the results of the last match.
    reading: bool,
    /// Lost for more than a moment, or did nothing for minutes. As of the last tick.
    away: bool,
    suggests: Option<Event>,
    result: Option<Score>,
    /// Where they come from. Never shown or written down.
    from: IpAddr,
    token: Token,
    /// Who they are and how they want to be shown, once they have proven it. Only for the
    /// leaderboards: everyone can play without.
    who: Option<(Id, NameCard)>,
    /// Who they are for their friends, and for whoever wants to hear no more of them. Proven
    /// as well, and everyone in the room gets to know it.
    friend: Option<Who>,
    outbox: Arc<Outbox>,
    connection: u64,
    /// How quickly their game answers, for the icon beside their name.
    answers: Answers,
    /// They have said something since the welcome, so they have the token to come back with.
    welcomed: bool,
    /// When the connection was lost.
    lost: Option<u64>,
    /// Left for good, but still shown until the match is over.
    gone: bool,
    last: State,
    /// Their ball, as far as we know, and who hit it last if not the owner.
    ball: Report,
    /// How much further it got than it can have flown, in cm. See `lead`.
    ball_lead: i64,
    hit_by: Option<u8>,
    strikes: u32,
    /// Where they were at some steps of the last seconds, along the road.
    trail: VecDeque<(u32, i32)>,
    /// Steps of the match for which we heard where they are, and what they drove. Without that a result is on no board.
    seen: u32,
    drove: Vec<CarKind>,
    counts: bool,
    lives: Lives,
    /// The step at which they were thrown out of their car. What it hit until then counts.
    fell: u32,
    /// How long their news takes, the last step at which they weren't simply driving, and the one
    /// until which another player's car may have pushed them into something.
    delay: Delay,
    idle: u32,
    pushed: u32,
    /// The step of their last punch.
    punched: u32,
    /// Of Cut Up, and the traffic around them there.
    run: cutup::Run,
    around: Option<Box<Traffic>>,
    /// Points of the rounds of Getaway before this one.
    loot: u32,
    /// Of mini golf, and the car they have in this match, which there can be another than theirs.
    round: putt::Round,
    playing_in: CarKind,
    /// What that is on.
    tires: sim::Tires,
    /// What chance gave them to roll down the hill in, and whether that is what they do.
    drawn: Option<CarKind>,
    downhill: bool,
    /// The last of their shoves and hits that we have dealt with.
    heard: u16,
    /// Their place on the grid, by which traffic knows them.
    slot: u8,
    /// The vehicle they drive or drove last, and what it drives like.
    ride: u16,
    driving: CarKind,
    /// The one they are trying to get into.
    wants: Option<u16>,
    /// How far they are ahead of what legs can do, in cm.
    lead: i64,
    /// What they last said is broken on it. `last` has what we make of that.
    claimed: protocol::Damage,
    /// Steps they have spent on repairs that aren't finished.
    work: u32,
    /// They may say something once this is less than a whole burst ahead.
    chatted: u64,
    /// The same for `ASK_BURST`.
    asked: u64,
    /// The same for waving and dancing, and whether they are at it.
    emoted: u64,
    showing: bool,
    /// Until when they talk through a loudspeaker.
    loud: u64,
    /// Until when their shoves have used up what there is of `REPLAY_BURST`, and the last one that counted of each
    /// vehicle, with its step.
    replayed: u64,
    shoved: Vec<(u16, u32)>,
    /// Last time they did something.
    touched: u64,
    /// The same without what a game says by itself while nobody sits at it.
    stirred: u64,
    /// Where what others say to them goes, if they want to hear it.
    ears: Option<Arc<Voicebox>>,
    /// The owner of the server has turned off their chat and voice, and whether they have read so.
    muted: Option<Muted>,
    knows_muted: bool,
    /// See `Room::settled`.
    settled: Vec<protocol::cards::Settled>,
    /// As a ghost they ride on something that we have elsewhere.
    strayed: bool,
    /// The computer plays them, this well.
    bot: Option<Skill>,
}

impl Drop for Seat {
    fn drop(&mut self) {
        self.ears.iter().for_each(|e| e.close());
        if self.bot.is_some() {
            // Whoever drives it can go home.
            self.outbox.close(Refusal::Expired);
        }
    }
}

struct Party {
    code: String,
    name: String,
    password: Password,
    /// Always there, and starts by itself: what to go back to when everyone has left.
    preset: Option<Preset>,
    /// Lobbies are listed in this order.
    order: u64,
    /// `NOBODY` if there is a `preset`.
    host: u8,
    setup: Setup,
    /// What may be played here.
    house: House,
    /// Party Night, while it is on.
    tonight: Option<night::Tonight>,
    phase: Phase,
    /// The host closes the meet, but some hands in the casino are still on.
    closing: bool,
    /// Server time, as of the last tick or message.
    now: u64,
    seats: Vec<Seat>,
    matches: u32,
    /// Of the current match.
    traffic: Option<Traffic>,
    contact: Contact,
    /// The hole of the putting course that is on.
    green: Option<Green>,
    /// The match of Getaway.
    robbery: Option<chase::Robbery>,
    pit: Option<cards::Pit>,
    parlor: Option<poker::Parlor>,
    bunker: slots::Bunker,
    dj: Option<protocol::dj::Show>,
    /// When all nine holes were done, if they are.
    signed: Option<u32>,
    next_id: u8,
    /// Last time somebody did something.
    touched: u64,
    hear: Hear,
    /// How many players fit in.
    capacity: u8,
    /// Those it should have, if there is room.
    bots: Bots,
    /// The last things said, for whoever joins. Never written anywhere else.
    chat: VecDeque<Line>,
    said: u32,
    /// When the next match starts by itself, or because the host counts down.
    starts: Option<u64>,
    /// How the last match ended, for those who come back while they still look at it.
    card: Option<Room>,
    /// What those have won who left, for when they come back.
    wins: Vec<(Who, u8)>,
    /// Who played the last match, from the first to the last. The next one starts the other way round.
    ranked: Vec<u8>,
    /// Those the host has removed.
    barred: Vec<Barred>,
    /// Somebody is back who wasn't there, and nobody was told yet.
    stale: bool,
    /// Where results go that are kept, and where it is counted what is played.
    tray: Option<Arc<Tray>>,
    reports: Option<Arc<Reports>>,
    /// Nobody was here since it was made ready for guests.
    fresh: bool,
    /// What everyone was told last about the room, and on which connections.
    told: Option<(Room, Vec<u64>)>,
    /// When that was, and whether there is something newer that can wait a little.
    told_at: u64,
    late: bool,
    /// The same about their connections, and when those were looked at.
    signals: Vec<(u8, Signal)>,
    weighed: u64,
}

pub struct Rooms {
    config: Arc<Config>,
    house: House,
    rooms: HashMap<String, Party>,
    connections: u64,
    tray: Option<Arc<Tray>>,
    reports: Option<Arc<Reports>>,
    passes: Vec<Pass>,
    /// Where bots go to work. Without it there are none.
    crew: Option<Sender<Hired>>,
}

/// Hands out bots, as long as there are some to be had.
struct Agency<'a> {
    /// How many more there can be, and in lobbies that players opened.
    spare: usize,
    spare_for_players: usize,
    connections: &'a mut u64,
    crew: Option<&'a Sender<Hired>>,
}

/// Somebody who was removed from a lobby, by whatever is known about them.
struct Barred {
    who: Option<Who>,
    from: Option<IpAddr>,
    /// Where they really came from, which counts against nobody else there unless it happens again.
    home: IpAddr,
    until: u64,
}

/// Lets one player into one lobby, once.
struct Pass {
    token: Token,
    code: String,
    who: Who,
    until: u64,
}

/// How long a pass is good for. The game uses it at once.
const PASS_TIME: u64 = 20_000_000;

pub fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("the system provides random numbers");
    bytes
}

fn new_code() -> String {
    // The slight bias from `%` doesn't matter here.
    random::<CODE_LENGTH>()
        .iter()
        .map(|b| CODE_ALPHABET[*b as usize % CODE_ALPHABET.len()] as char)
        .collect()
}

fn new_seed() -> u64 {
    1 + u16::from_le_bytes(random()) as u64 % 9999
}

/// Takes the same time however much of a guess is right.
pub fn is_password(right: &Password, guess: &Password) -> bool {
    let fixed = |p: &Password| {
        let mut bytes = [0; 4 * protocol::PASSWORD_LENGTH + 1];
        let length = p.0.len().min(bytes.len() - 1);
        bytes[..length].copy_from_slice(&p.0.as_bytes()[..length]);
        bytes[4 * protocol::PASSWORD_LENGTH] = length as u8;
        bytes
    };
    fixed(right).ct_eq(&fixed(guess)).into()
}

impl Rooms {
    pub fn new(config: Config) -> Self {
        let mut rooms = Self { rooms: HashMap::new(), connections: 0, house: config.house(), config: Arc::new(config), tray: None, reports: None, passes: Vec::new(), crew: None };
        for preset in rooms.config.lobbies.clone() {
            let (name, password) = (preset.name.clone(), preset.password.clone());
            rooms.open(name, password, Some(preset), 0);
        }
        rooms
    }

    /// Has what players say about each other written down.
    pub fn with_reports(mut self, reports: Option<Arc<Reports>>) -> Self {
        self.house.reports = reports.is_some();
        self.rooms.values_mut().for_each(|p| p.reports = reports.clone());
        self.reports = reports;
        self
    }

    /// Has the results of matches kept.
    pub fn with_boards(mut self, tray: Option<Arc<Tray>>) -> Self {
        self.rooms.values_mut().for_each(|p| p.tray = tray.clone());
        self.tray = tray;
        self
    }

    /// Has somebody to drive the bots.
    pub fn with_crew(mut self, crew: Sender<Hired>) -> Self {
        self.crew = Some(crew);
        self
    }

    /// Somebody has proven who sits in this seat. False if nobody does.
    pub fn know(&mut self, code: &str, token: &Token, id: Id, card: NameCard) -> bool {
        if let Some(why) = self.banned(&id.code().0) {
            let party = self.rooms.get_mut(code);
            if let Some((party, at)) = party.and_then(|p| p.seats.iter().position(|s| !s.gone && bool::from(s.token.ct_eq(token))).map(|at| (p, at))) {
                party.seats[at].outbox.close(why);
                let id = party.seats[at].id;
                party.leave(id, party.now);
                party.announce();
            }
            self.drop_empty();
            return false;
        }
        let party = self.rooms.get_mut(code);
        let seat = party.and_then(|p| p.seats.iter_mut().find(|s| !s.gone && bool::from(s.token.ct_eq(token))));
        seat.map(|s| s.who = Some((id, card))).is_some()
    }

    /// The same, for friends and for muting.
    pub fn recognize(&mut self, code: &str, token: &Token, who: Who, now: u64) {
        let banned = self.banned(&who);
        let Some(party) = self.rooms.get_mut(code) else { return };
        let Some(at) = party.seats.iter().position(|s| !s.gone && bool::from(s.token.ct_eq(token))) else { return };
        if party.seats[at].friend == Some(who) {
            return;
        }
        // The host may have been here first, but nobody can be put out by whoever comes later.
        let unwanted = party.host_shuns(&who) && party.host != party.seats[at].id;
        let barred = party.barred.iter().any(|b| b.until > now && b.who == Some(who));
        let seat = &mut party.seats[at];
        if let Some(why) = banned {
            seat.outbox.close(why);
            let id = seat.id;
            party.leave(id, now);
        } else if barred || unwanted {
            // Back from another address, or blocked by the host. Nobody can tell which.
            seat.outbox.close(Refusal::NoEntry);
            let id = seat.id;
            party.leave(id, now);
        } else {
            let id = seat.id;
            party.meet(id, who);
        }
        party.announce();
        self.drop_empty();
    }

    /// What they read about it, if they are.
    pub fn banned(&self, who: &Who) -> Option<Refusal> {
        self.reports.as_ref().and_then(|r| r.banned(who))
    }

    /// The owner turns off the chat and the voice of somebody, who reads why and until when if they are here.
    pub fn mute(&mut self, who: Who, muted: &Muted) {
        for party in self.rooms.values_mut() {
            let here: Vec<u8> = party.seats.iter().filter(|s| !s.gone && s.friend == Some(who)).map(|s| s.id).collect();
            for id in here {
                if let Some(seat) = party.seat(id) {
                    (seat.muted, seat.knows_muted) = (Some(muted.clone()), false);
                }
                party.is_muted(id);
            }
        }
    }

    /// What somebody who is here right now calls themselves.
    pub fn name_of(&self, who: &Who) -> Option<String> {
        let mut seats = self.rooms.values().flat_map(|p| &p.seats);
        seats.find(|s| !s.gone && s.friend == Some(*who)).map(|s| s.name.clone())
    }

    pub fn unmute(&mut self, who: Who) {
        let seats = self.rooms.values_mut().flat_map(|p| &mut p.seats);
        seats.filter(|s| s.friend == Some(who)).for_each(|s| s.muted = None);
    }

    /// What the owner sees: every lobby that somebody is in. Only a short look, as all lobbies wait meanwhile.
    pub fn look(&self) -> Here {
        let lobbies = self.rooms.values().filter(|p| p.people() > 0).map(|p| Seen {
            code: p.code.clone(),
            name: p.name.clone(),
            kind: p.kind(),
            road: p.setup.road,
            players: p.people(),
            seats: p.places().into(),
            locked: !p.password.0.is_empty(),
            fixed: p.preset.is_some(),
        });
        Here { lobbies: lobbies.collect(), players: self.count().1, most: self.config.max_players, chat: self.house.chat }
    }

    /// The owner closes a lobby that a player opened. Its name, if there was one.
    pub fn close(&mut self, code: &str) -> Option<String> {
        let party = self.rooms.get(code).filter(|p| p.preset.is_none())?;
        party.seats.iter().for_each(|s| s.outbox.close(Refusal::LetGo));
        self.rooms.remove(code).map(|p| p.name)
    }

    /// A line from the owner in the chat of every lobby. How many people it went to.
    pub fn tell_all(&mut self, text: &str) -> usize {
        if !self.house.chat {
            return 0;
        }
        let mut told = 0;
        for party in self.rooms.values_mut() {
            let line = party.from_server(text);
            for seat in party.seats.iter().filter(|s| !s.gone && s.lost.is_none() && s.bot.is_none()) {
                seat.outbox.chat(line.clone());
                told += 1;
            }
        }
        told
    }

    /// Out of every lobby, for whoever was just banned.
    pub fn put_out(&mut self, who: Who, now: u64, why: Refusal) {
        for party in self.rooms.values_mut() {
            while let Some(seat) = party.seats.iter().find(|s| !s.gone && s.friend == Some(who)) {
                seat.outbox.close(why);
                let id = seat.id;
                party.leave(id, now);
                party.announce();
            }
        }
        self.drop_empty();
    }

    /// What friends see of whoever sits in this seat, and whether they are the host.
    pub fn spot(&self, code: &str, token: &Token) -> Option<(Spot, bool)> {
        let party = self.rooms.get(code)?;
        let seat = party.seats.iter().find(|s| !s.gone && bool::from(s.token.ct_eq(token)))?;
        let spot = Spot::Room {
            code: party.code.clone(),
            name: party.name.clone(),
            // One drives right into a meet.
            playing: party.is_busy() && !party.setup.is_meet(),
            locked: !party.password.0.is_empty(),
            players: party.people() as u8,
            seats: party.places(),
        };
        Some((spot, seat.id == party.host))
    }

    /// The way in for somebody who was invited from the seat with this token. Only the host
    /// can let somebody in without the password, and has to be there still.
    pub fn way(&mut self, code: &str, inviter: &Token, who: Who, now: u64) -> Result<Way, NoWay> {
        let party = self.rooms.get(code).ok_or(NoWay::Over)?;
        if party.people() >= party.places() as usize || self.is_full() {
            return Err(NoWay::Full);
        }
        let by_host = self.spot(code, inviter).is_some_and(|s| s.1);
        if let Some(party) = self.rooms.get_mut(code).filter(|_| by_host) {
            // The host has changed their mind.
            party.barred.retain(|b| b.who != Some(who));
        }
        let pass = by_host.then(|| {
            let token = random();
            self.passes.retain(|p| p.until > now && p.who != who);
            self.passes.push(Pass { token, code: code.into(), who, until: now + PASS_TIME });
            token
        });
        Ok(Way { code: code.into(), pass })
    }

    /// Makes an empty room and returns its code.
    fn open(&mut self, name: String, password: Password, preset: Option<Preset>, now: u64) -> String {
        let code = loop {
            let code = new_code();
            if !self.rooms.contains_key(&code) {
                break code;
            }
        };
        self.connections += 1;
        let mut party = Party {
            code: code.clone(),
            name,
            password,
            order: self.connections,
            host: if preset.is_some() { NOBODY } else { 0 },
            capacity: preset.as_ref().map_or(self.config.seats, |p| p.seats),
            bots: preset.as_ref().map_or(Bots::default(), |p| p.bots),
            // What is always there can be anything, whatever players may choose.
            house: if preset.is_some() { House::default() } else { self.house.clone() },
            preset,
            setup: self.house.setup(new_seed()),
            tonight: None,
            phase: Phase::Lobby,
            now,
            seats: Vec::new(),
            matches: 0,
            traffic: None,
            contact: Contact::default(),
            green: None,
            robbery: None,
            closing: false,
            pit: None,
            parlor: None,
            bunker: slots::Bunker::default(),
            dj: None,
            signed: None,
            next_id: 0,
            touched: now,
            hear: if self.house.voice { Hear::default() } else { Hear::Off },
            chat: VecDeque::new(),
            said: 0,
            starts: None,
            card: None,
            wins: Vec::new(),
            ranked: Vec::new(),
            barred: Vec::new(),
            stale: false,
            tray: self.tray.clone(),
            reports: self.reports.clone(),
            fresh: true,
            told: None,
            told_at: 0,
            late: false,
            signals: Vec::new(),
            weighed: now,
        };
        party.reset();
        self.rooms.insert(code.clone(), party);
        code
    }

    /// What anyone may know about the lobbies: those that are always there first, then
    /// those that are good to join.
    pub fn list(&self) -> Lobbies {
        let mut all: Vec<&Party> = self.rooms.values().collect();
        all.sort_by_key(|p| {
            let playing = p.is_busy();
            let few = (p.places() as usize).saturating_sub(p.people());
            let rank = if p.preset.is_some() { (false, false, 0) } else { (few == 0, playing, few) };
            (p.preset.is_none(), rank, p.order)
        });
        let more = all.len().saturating_sub(MAX_LISTED) as u16;
        let lobby = |p: &&Party| Lobby {
            code: p.code.clone(),
            name: p.name.clone(),
            mode: p.event().mode,
            road: p.event().road,
            players: p.people() as u8,
            bots: p.bots_here() as u8,
            seats: p.places(),
            playing: p.is_busy(),
            locked: !p.password.0.is_empty(),
            permanent: p.preset.is_some(),
        };
        let lobbies = all.iter().take(MAX_LISTED).map(lobby).collect();
        Lobbies {
            gate: Gate::Open,
            house: self.house.clone(),
            players: self.count().1.min(self.config.max_players) as u16,
            max_players: self.config.max_players as u16,
            lobbies,
            more,
            may_create: self.may_create().is_ok(),
        }
    }

    /// What those hear who don't have the password of the server.
    pub fn outside(&self, gate: Gate) -> Lobbies {
        let house = House { name: self.house.name.clone(), ..House::default() };
        Lobbies { gate, house, ..Lobbies::default() }
    }

    /// Whether this opens the door to the server itself.
    fn may_enter(&self, password: &Password, may_guess: bool) -> Result<(), Refusal> {
        if self.config.password.0.is_empty() {
            Ok(())
        } else if password.0.is_empty() {
            Err(Refusal::ServerLocked)
        } else if !may_guess {
            Err(Refusal::TooManyGuesses)
        } else if !is_password(&self.config.password, password) {
            Err(Refusal::ServerLocked)
        } else {
            Ok(())
        }
    }

    fn may_create(&self) -> Result<(), Refusal> {
        let made = self.rooms.values().filter(|p| p.preset.is_none()).count();
        if !self.config.may_create {
            Err(Refusal::NoCreating)
        } else if made >= self.config.max_rooms || self.is_full() {
            Err(Refusal::ServerFull)
        } else {
            Ok(())
        }
    }

    fn is_full(&self) -> bool {
        self.count().1 >= self.config.max_players
    }

    /// Rooms and seated players, without the bots.
    pub fn count(&self) -> (usize, usize) {
        (self.rooms.len(), self.rooms.values().map(Party::people).sum())
    }

    pub fn bots(&self) -> usize {
        self.rooms.values().map(Party::bots_here).sum()
    }

    /// Seats a player and queues their welcome. Without `may_guess`, passwords are
    /// not even looked at.
    pub fn enter(
        &mut self,
        now: u64,
        from: IpAddr,
        hello: Hello,
        may_guess: bool,
        outbox: Arc<Outbox>,
    ) -> Result<Key, Refusal> {
        self.connections += 1;
        let connection = self.connections;
        // Some numbers are of vehicles that nobody can choose, and a game can't read a room with one of those.
        let car = if protocol::is_car(hello.car) { CarKind::from_index(hello.car) } else { CarKind::default() };
        let is_back = matches!(hello.enter, Enter::Resume { .. });
        if !is_back {
            self.may_enter(&hello.password, may_guess)?;
        }
        let is_full = self.is_full();
        let from = network(from);
        let (code, player) = match hello.enter {
            Enter::Create { name, password } => {
                self.may_create()?;
                if !self.house.passwords && !password.0.is_empty() {
                    return Err(Refusal::NoPasswords);
                }
                let name = protocol::clean_lobby_name(&name)
                    .unwrap_or_else(|| protocol::default_lobby_name(&hello.name));
                let code = self.open(name, password, None, now);
                let party = self.rooms.get_mut(&code).expect("just opened");
                (code, party.sit(&hello.name, car, hello.look, outbox, connection))
            }
            Enter::Join { code, password } => {
                let code = clean_code(&code).ok_or(Refusal::NoSuchRoom)?;
                let party = self.rooms.get_mut(&code).ok_or(Refusal::NoSuchRoom)?;
                if party.barred.iter().any(|b| b.until > now && b.from == Some(from)) {
                    return Err(Refusal::NoEntry);
                } else if party.people() >= party.places() as usize {
                    return Err(Refusal::RoomFull);
                } else if is_full {
                    return Err(Refusal::ServerFull);
                }
                if !party.password.0.is_empty() {
                    if password.0.is_empty() {
                        return Err(Refusal::NeedsPassword);
                    } else if !may_guess {
                        return Err(Refusal::TooManyGuesses);
                    } else if !is_password(&party.password, &password) {
                        return Err(Refusal::WrongPassword);
                    }
                }
                let left = party.make_room();
                let id = party.sit(&hello.name, car, hello.look, outbox, connection);
                party.takes_over(id, left);
                (code, id)
            }
            Enter::Invited { code, pass } => {
                let found = self.passes.iter().position(|p| p.until > now && p.code == code && bool::from(p.token.ct_eq(&pass)));
                let pass = self.passes.swap_remove(found.ok_or(Refusal::InvitationOver)?);
                if let Some(why) = self.banned(&pass.who) {
                    return Err(outbox.fit(why));
                }
                let party = self.rooms.get_mut(&code).ok_or(Refusal::NoSuchRoom)?;
                if party.host_shuns(&pass.who) {
                    return Err(Refusal::NoEntry);
                } else if party.people() >= party.places() as usize {
                    return Err(Refusal::RoomFull);
                } else if is_full {
                    return Err(Refusal::ServerFull);
                }
                let left = party.make_room();
                let id = party.sit(&hello.name, car, hello.look, outbox, connection);
                party.takes_over(id, left);
                party.meet(id, pass.who);
                (code, id)
            }
            Enter::Resume { code, token } => {
                let party = self.rooms.get_mut(&code).ok_or(Refusal::Expired)?;
                let seat = party
                    .seats
                    .iter_mut()
                    .find(|s| !s.gone && bool::from(s.token.ct_eq(&token)))
                    .ok_or(Refusal::Expired)?;
                seat.outbox = outbox;
                seat.connection = connection;
                seat.answers = Answers::default();
                (seat.lost, seat.welcomed) = (None, true);
                (code, seat.id)
            }
        };
        let party = self.rooms.get_mut(&code).expect("found above");
        (party.touched, party.now) = (now, now);
        if let Some(step) = party.step_now() {
            party.bunker.back(player, step);
        }
        let room = party.view();
        let seat = party.seat(player).expect("seated above");
        (seat.touched, seat.away, seat.from) = (now, false, from);
        if !is_back {
            // A game comes back by itself.
            seat.stirred = now;
        }
        let outbox = seat.outbox.clone();
        let room = Room { settled: seat.settled.clone(), ..room };
        outbox.greeting(Greeting::Welcome { you: player, token: seat.token, room, house: self.house.clone() });
        // Only from those who are here: whoever blocked somebody knows them by their seat, not by a name.
        let seats = &party.seats;
        let here = |line: &&Line| {
            let you = seats.iter().find(|s| s.id == player);
            seats.iter().any(|s| s.id == line.from && !s.gone && s.name == line.name && you.is_some_and(|y| !apart(s, y)))
        };
        party.chat.iter().filter(here).for_each(|line| outbox.chat(line.clone()));
        if !party.signals.is_empty() {
            outbox.signals(party.signals.clone());
        }
        party.catch_up(player);
        party.announce();
        Ok(Key { code, player, connection })
    }

    /// An error means the connection must be closed.
    pub fn receive(&mut self, now: u64, key: &Key, message: ToServer) -> Result<(), Refusal> {
        let party = self.rooms.get_mut(&key.code).ok_or(Refusal::Expired)?;
        party.now = now;
        let (config, house) = (&self.config, &self.house);
        let is_host = party.host == key.player;
        let phase = party.phase;
        let seat = party
            .seats
            .iter_mut()
            .find(|s| s.id == key.player && s.connection == key.connection && !s.gone)
            .ok_or(Refusal::Expired)?;
        seat.welcomed = true;
        let bot = seat.bot.is_some();
        if !matches!(message, ToServer::Ping(_) | ToServer::Echo(_)) {
            seat.touched = now;
            party.stale |= std::mem::take(&mut seat.away);
        }
        // A game tells where its car stands and whom to keep away all by itself.
        if !matches!(message, ToServer::Ping(_) | ToServer::Echo(_) | ToServer::Play(_) | ToServer::Shun(_)) {
            seat.stirred = now;
        }
        match message {
            ToServer::Ping(sent) => {
                seat.answers.ask(now);
                seat.outbox.pong(sent, now);
                return Ok(());
            }
            ToServer::Echo(stamp) => {
                seat.answers.answer(stamp, now);
                return Ok(());
            }
            ToServer::Play(play) => {
                seat.outbox.confirm(play.seen);
                return party.play(key.player, play, now);
            }
            ToServer::Say(say) => {
                if !bot {
                    party.touched = now;
                }
                if house.chat {
                    party.say(key.player, say, now);
                } else {
                    seat.outbox.notice(Notice::NotHere);
                }
                return Ok(());
            }
            ToServer::Emote(emote) => {
                if !bot {
                    party.touched = now;
                }
                party.emote(key.player, emote, now);
                return Ok(());
            }
            _ if bot => {}
            _ => party.touched = now,
        }
        // One can turn these back and forth as fast as one likes, and everybody gets the whole room each time.
        let often = matches!(message, ToServer::Ready(_) | ToServer::Color(_) | ToServer::Car(_) | ToServer::Look(_) | ToServer::Setup(_) | ToServer::Bots(_) | ToServer::Hear(_) | ToServer::Back | ToServer::Countdown(false)
            | ToServer::Table(_) | ToServer::Poker(_) | ToServer::Slots(_) | ToServer::Song(_) | ToServer::Tip(_));
        let asks = matches!(message, ToServer::Suggest(_) | ToServer::Countdown(true) | ToServer::Remove(_) | ToServer::MakeHost(_) | ToServer::Watch(_) | ToServer::Shun(_) | ToServer::PickRule(_) | ToServer::Complain { .. });
        let refused = match message {
            _ if asks && seat.asks_too_much(now) => Some(Notice::TooChatty),
            ToServer::Ready(ready) => {
                // Without a host, being ready at the results asks for another match.
                if phase == Phase::Lobby && (party.preset.is_some() || !seat.reading) {
                    seat.ready = ready;
                } else if phase == Phase::Between {
                    party.has_seen(key.player, ready, now);
                }
                None
            }
            ToServer::Complain { about, why } => {
                let answer = match &self.reports {
                    Some(reports) => party.complain(key.player, about, why, reports),
                    None => Notice::NotHere,
                };
                // Nobody else learns of it, not even from a room that is sent again.
                if let Some(seat) = party.seat(key.player) {
                    seat.outbox.notice(answer);
                }
                return Ok(());
            }
            ToServer::PickRule(which) => party.pick_rule(key.player, which, now),
            ToServer::Back => {
                seat.reading = false;
                None
            }
            ToServer::Color(color) => {
                if phase != Phase::Lobby {
                    Some(Notice::NotNow)
                } else if color >= COLORS {
                    return Err(Refusal::Kicked);
                } else {
                    let own = seat.color;
                    match party.seats.iter_mut().find(|s| s.color == color && s.id != key.player) {
                        Some(other) if other.bot.is_none() => Some(Notice::ColorTaken),
                        other => {
                            // Bots don't mind.
                            if let Some(bot) = other {
                                bot.color = own;
                            }
                            party.seat(key.player).expect("checked above").color = color;
                            None
                        }
                    }
                }
            }
            ToServer::Car(car) => {
                if !protocol::is_car(car) {
                    return Err(Refusal::Kicked);
                } else if seat.playing && matches!(phase, Phase::Playing { .. }) && !party.setup.is_meet() {
                    Some(Notice::NotNow)
                } else {
                    seat.car = CarKind::from_index(car);
                    party.swap_car(key.player);
                    None
                }
            }
            ToServer::Look(look) => {
                seat.look = look.tidy();
                // Each car has its own, and the game says which once it knows what they drive.
                party.fit_tires(key.player, now);
                None
            }
            ToServer::Setup(setup) => {
                if !setup.is_valid() {
                    return Err(Refusal::Kicked);
                } else if !is_host {
                    Some(Notice::HostOnly)
                } else if phase != Phase::Lobby {
                    Some(Notice::NotNow)
                } else if !house.allows(&setup) {
                    Some(Notice::NotHere)
                } else if party.people() > setup.tidy().seats() as usize {
                    Some(Notice::TooMany)
                } else {
                    // Events of an evening and silly rules are up to us.
                    let evening = if setup.is_party() { setup.evening } else { protocol::Evening::None };
                    party.setup = Setup { evening, silly: None, ..setup }.tidy();
                    party.bots.count = party.bots.count.min(party.places() - 1);
                    None
                }
            }
            ToServer::Bots(bots) => {
                if !is_host {
                    Some(Notice::HostOnly)
                } else if phase != Phase::Lobby {
                    Some(Notice::NotNow)
                } else if !house.bots || self.crew.is_none() {
                    Some(Notice::NotHere)
                } else {
                    party.bots = Bots { count: bots.count.min(party.places() - 1).min(MAX_BOTS), ..bots };
                    None
                }
            }
            ToServer::Hear(hear) => {
                if !is_host {
                    Some(Notice::HostOnly)
                } else if !house.voice {
                    Some(Notice::NotHere)
                } else {
                    party.hear = hear;
                    None
                }
            }
            ToServer::Start => {
                if !is_host {
                    Some(Notice::HostOnly)
                } else if phase != Phase::Lobby {
                    Some(Notice::NotNow)
                } else {
                    party.start(now)
                }
            }
            ToServer::CloseMeet => {
                if is_host { party.close_meet() } else { Some(Notice::HostOnly) }
            }
            ToServer::Table(wish) => party.at_the_table(key.player, wish),
            ToServer::Poker(wish) => party.at_poker(key.player, wish),
            ToServer::Slots(wish) => party.at_the_slots(key.player, wish),
            ToServer::Song(song) => party.ask_dj(key.player, song),
            ToServer::Tip(favor) => party.tip_dj(key.player, favor),
            ToServer::Countdown(on) => {
                if !is_host {
                    Some(Notice::HostOnly)
                } else if phase != Phase::Lobby {
                    Some(Notice::NotNow)
                } else if on {
                    party.count_down(now)
                } else {
                    party.starts = None;
                    None
                }
            }
            ToServer::Suggest(event) => {
                if is_host {
                    Some(Notice::NotNow)
                } else if party.preset.is_some() || event.is_some_and(|e| !house.offers(e)) {
                    Some(Notice::NotHere)
                } else {
                    seat.suggests = event;
                    None
                }
            }
            ToServer::Remove(id) => {
                if !is_host {
                    Some(Notice::HostOnly)
                } else if id == key.player {
                    Some(Notice::NotNow)
                } else {
                    party.remove(id, now)
                }
            }
            ToServer::MakeHost(id) => {
                let next = party.seats.iter_mut().find(|s| s.id == id && s.bot.is_none() && !s.gone && s.lost.is_none());
                match next {
                    _ if !is_host => Some(Notice::HostOnly),
                    None => Some(Notice::NotNow),
                    Some(next) => {
                        next.suggests = None;
                        party.host = id;
                        None
                    }
                }
            }
            ToServer::Watch(on) => {
                let playing = matches!(phase, Phase::Playing { .. });
                if on && (!playing || seat.playing) {
                    Some(Notice::NotNow)
                } else {
                    let did = std::mem::replace(&mut seat.watching, on);
                    if on && !did {
                        party.catch_up(key.player);
                    }
                    None
                }
            }
            ToServer::Shun(list) => {
                seat.shuns = list;
                party.who_shuns_whom();
                None
            }
            ToServer::Finish(finish) => {
                if let Phase::Playing { start, .. } = phase {
                    party.finish(key.player, finish, tick_at(start, now), config)?;
                }
                None
            }
            ToServer::Putted(putted) => {
                if let Phase::Playing { start, .. } = phase {
                    party.putted(key.player, putted, tick_at(start, now))?;
                }
                None
            }
            ToServer::GoOn(hole) => {
                if let Phase::Playing { start, .. } = phase {
                    party.wants_on(key.player, hole, tick_at(start, now));
                }
                None
            }
            ToServer::Spikes => {
                let there = match phase {
                    Phase::Playing { start, .. } => party.wants_spikes(key.player, tick_at(start, now)),
                    _ => false,
                };
                (!there).then_some(Notice::NotNow)
            }
            ToServer::Leave => {
                party.leave(key.player, now);
                None
            }
            // Handled above.
            ToServer::Ping(_) | ToServer::Echo(_) | ToServer::Play(_) | ToServer::Say(_) | ToServer::Emote(_) => None,
        };
        if let Some(notice) = refused {
            if let Some(seat) = party.seat(key.player) {
                seat.outbox.notice(notice);
            }
        } else if often && now.saturating_sub(party.told_at) < ROOM_EVERY {
            party.late = true;
        } else {
            party.announce();
            if party.is_empty() {
                self.drop_empty();
            }
        }
        Ok(())
    }

    /// A bot that can't go on gives up its seat.
    pub fn dismiss(&mut self, now: u64, key: &Key) {
        let Some(party) = self.rooms.get_mut(&key.code) else { return };
        if party.seats.iter().any(|s| s.connection == key.connection && s.bot.is_some()) {
            party.leave(key.player, now);
            party.announce();
        }
    }

    /// Opens a player's ears. Whoever listened with the same token before is cut off.
    pub fn listen(&mut self, listen: &Listen) -> Option<(Key, Arc<Voicebox>)> {
        let party = self.rooms.get_mut(&listen.code).filter(|_| self.house.voice)?;
        let mut seats = party.seats.iter_mut();
        let seat = seats.find(|s| !s.gone && bool::from(s.token.ct_eq(&listen.token)))?;
        let voicebox = Arc::new(Voicebox::default());
        if let Some(old) = seat.ears.replace(voicebox.clone()) {
            old.close();
        }
        let key = Key { code: listen.code.clone(), player: seat.id, connection: seat.connection };
        Some((key, voicebox))
    }

    /// Passes on what a player says to everyone who hears them now.
    pub fn speak(&mut self, now: u64, key: &Key, frame: Spoken) {
        let Some(party) = self.rooms.get_mut(&key.code) else { return };
        party.touched = now;
        let Some(speaker) = party.seat(key.player).filter(|s| !s.gone) else { return };
        (speaker.touched, speaker.stirred) = (now, now);
        if speaker.muted.is_some() && party.is_muted(key.player) {
            return;
        }
        let Some(speaker) = party.seats.iter().find(|s| s.id == key.player) else { return };
        let others = party.seats.iter().filter(|s| s.id != speaker.id && !s.gone);
        for listener in others.filter(|l| party.hears(l, speaker, now)) {
            if let Some(ears) = &listener.ears {
                ears.put(Spoken { from: speaker.id, ..frame.clone() }, std::time::Instant::now());
            }
        }
    }

    /// The connection ended. The seat is kept for a while, unless they hung up before they heard that they have one: nobody
    /// could come back to that.
    pub fn disconnected(&mut self, now: u64, key: &Key) {
        let Some(party) = self.rooms.get_mut(&key.code) else { return };
        let seat = party.seats.iter_mut().find(|s| s.id == key.player);
        if let Some(seat) = seat.filter(|s| s.connection == key.connection && !s.gone) {
            if seat.welcomed {
                seat.lost = Some(now);
            } else {
                party.leave(key.player, now);
            }
            party.announce();
        }
        self.drop_empty();
    }

    /// Runs everything that depends on time. Call many times per second. Returns whether
    /// any match is running.
    pub fn tick(&mut self, now: u64) -> bool {
        let config = self.config.clone();
        let (mut all, mut of_players) = (0, 0);
        for party in self.rooms.values() {
            all += party.bots_here();
            of_players += if party.preset.is_none() { party.bots_here() } else { 0 };
        }
        let most = if self.crew.is_some() { config.max_bots } else { 0 };
        let mut agency = Agency {
            spare: most.saturating_sub(all),
            spare_for_players: most.div_ceil(2).saturating_sub(of_players),
            connections: &mut self.connections,
            crew: self.crew.as_ref(),
        };
        for party in self.rooms.values_mut() {
            party.now = now;
            if party.is_busy() {
                // However quiet a match is, the lobby stays open when it ends.
                party.touched = now;
            }
            let expired: Vec<u8> = party
                .seats
                .iter()
                .filter(|s| !s.gone && s.lost.is_some_and(|t| now.saturating_sub(t) >= micros(config.reconnect)))
                .map(|s| s.id)
                .collect();
            for &id in &expired {
                party.leave(id, now);
            }
            party.drive_traffic(now);
            let ended = party.check_time(now, &config);
            let missed = party.look_around(now, &config) | party.keep_evening(now);
            let moved = if party.preset.is_some() { party.run_itself(now, &config, &mut agency) } else { party.go_at_zero(now) };
            let staffed = party.staff(&mut agency);
            let dealt = party.shut() | party.keep_table() | party.keep_poker() | party.keep_slots() | party.keep_dj();
            let late = party.late && now.saturating_sub(party.told_at) >= ROOM_EVERY;
            if dealt || !expired.is_empty() || ended || missed || moved || staffed || late {
                party.announce();
            }
            party.weigh_signals(now);
            let idle = now.saturating_sub(party.touched) >= micros(config.idle);
            if idle && party.preset.is_none() && !party.is_busy() {
                for seat in party.seats.drain(..) {
                    seat.outbox.close(Refusal::Idle);
                }
            }
        }
        self.drop_empty();
        self.rooms.values().any(Party::is_busy)
    }

    fn drop_empty(&mut self) {
        self.rooms.retain(|_, party| {
            let empty = party.is_empty();
            // Once is enough, until somebody comes in again.
            if empty && party.preset.is_some() && !(party.fresh && party.seats.is_empty()) {
                party.reset();
            }
            !empty || party.preset.is_some()
        });
    }

    pub fn close_all(&mut self) {
        for party in self.rooms.values() {
            for seat in &party.seats {
                seat.outbox.close(Refusal::ShuttingDown);
            }
        }
        self.rooms.clear();
    }
}

fn micros(d: std::time::Duration) -> u64 {
    d.as_micros() as u64
}

fn tick_at(start: u64, now: u64) -> u32 {
    (now.saturating_sub(start) as u128 * TICK_RATE as u128 / 1_000_000) as u32
}

/// A little more than the distance at which voices have faded away, since cars
/// move while the sound travels.
const EARSHOT: i64 = (protocol::EARSHOT * 100.0) as i64 + 50_00;
const LOUD: i64 = (protocol::LOUD * 100.0) as i64 + 50_00;

impl Party {
    /// Whether one player hears the other right now.
    fn hears(&self, listener: &Seat, speaker: &Seat, now: u64) -> bool {
        if apart(listener, speaker) {
            return false;
        }
        let Phase::Playing { start, .. } = self.phase else { return true };
        let tick = tick_at(start, now);
        // Done, or not in it at all. On the endless highway also until the next run.
        let looks_on = |s: &Seat| !s.playing || s.result.is_some() || s.run.is_cleared(tick);
        // The police share a radio, and the robber is always on it: a voice that only the police nearby
        // got would tell them, or a changed game, that the robber is near.
        let radio = || self.robbery.as_ref().is_some_and(|r| r.heist.robber != listener.id);
        match self.hear {
            Hear::Natural | Hear::All => true,
            // Those who wait for the next match are still in the lobby together.
            Hear::Off => !listener.playing && !speaker.playing,
            Hear::Nearby => match (looks_on(listener), looks_on(speaker)) {
                (false, false) => radio() || {
                    let (here, there) = (listener.position(), speaker.position());
                    let road = sim::Road::from_index(self.setup.road);
                    // They may be a lap apart and still side by side.
                    let there = if road.is_dirt() { (road.near(0.0, there as f32 / 100.0, here as f32 / 100.0).1 * 100.0) as i64 } else { there };
                    between(road, here, there) <= if speaker.loud > now { LOUD } else { EARSHOT }
                },
                (ours, theirs) => ours && theirs,
            },
        }
    }

    /// Now we know who sits there: somebody who may have been here before.
    fn meet(&mut self, id: u8, who: Who) {
        let before = self.wins.iter().position(|w| w.0 == who).map_or(0, |i| self.wins.swap_remove(i).1);
        let muted = self.reports.as_ref().and_then(|r| r.muted(&who));
        if let Some(seat) = self.seat(id) {
            seat.friend = Some(who);
            seat.wins = seat.wins.saturating_add(before);
            (seat.muted, seat.knows_muted) = (muted, false);
        }
        self.give_back(id, who);
        self.who_shuns_whom();
    }

    /// Whether the host has blocked this player.
    fn host_shuns(&self, who: &Who) -> bool {
        self.seats.iter().any(|s| s.id == self.host && !s.gone && s.has_blocked(who))
    }

    /// Whom of those who are here everybody has blocked. For whenever one of them says so, or
    /// proves who they are.
    fn who_shuns_whom(&mut self) {
        let known: Vec<(u8, Who)> = self.seats.iter().filter_map(|s| Some((s.id, s.friend?))).collect();
        for seat in &mut self.seats {
            seat.shunned = known.iter().filter(|(id, who)| *id != seat.id && seat.has_blocked(who)).map(|k| k.0).collect();
        }
    }

    fn seat(&mut self, id: u8) -> Option<&mut Seat> {
        self.seats.iter_mut().find(|s| s.id == id)
    }

    fn sit(&mut self, name: &str, car: CarKind, look: Look, outbox: Arc<Outbox>, connection: u64) -> u8 {
        self.fresh = false;
        // A lobby that never closes comes round to the same numbers again.
        while self.next_id == NOBODY || self.seats.iter().any(|s| s.id == self.next_id) {
            self.next_id = self.next_id.wrapping_add(1);
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        self.seats.iter_mut().for_each(|s| s.told.retain(|t| *t != id));
        // Whoever has left needs neither their color nor their name.
        let color = (0..COLORS).find(|c| self.seats.iter().all(|s| s.gone || s.color != *c)).unwrap_or(0);
        // Two people with the same name get numbers.
        let base = clean_name(name);
        // Nobody writes as the owner does, however they spell it.
        let letters: String = base.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
        let base = if letters == SERVER.to_lowercase() { clean_name("") } else { base };
        let mut name = base.clone();
        let mut number = 2;
        while self.seats.iter().any(|s| !s.gone && s.name == name) {
            let short: String = base.chars().take(protocol::NAME_LENGTH - 2).collect();
            name = format!("{} {number}", short.trim_end());
            number += 1;
        }
        self.seats.push(Seat {
            id,
            name,
            color,
            car,
            look: look.tidy(),
            ready: false,
            playing: false,
            watching: false,
            wins: 0,
            points: Default::default(),
            shuns: Vec::new(),
            shunned: Vec::new(),
            told: Vec::new(),
            reading: false,
            away: false,
            suggests: None,
            result: None,
            from: IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED),
            token: random(),
            who: None,
            friend: None,
            outbox,
            connection,
            answers: Answers::default(),
            welcomed: false,
            lost: None,
            gone: false,
            last: State::default(),
            ball: Report::default(),
            ball_lead: 0,
            hit_by: None,
            strikes: 0,
            trail: VecDeque::new(),
            seen: 0,
            drove: Vec::new(),
            counts: false,
            lives: Lives::default(),
            fell: 0,
            delay: Delay::default(),
            idle: 0,
            pushed: 0,
            punched: 0,
            run: cutup::Run::default(),
            around: None,
            loot: 0,
            round: putt::Round::default(),
            playing_in: car,
            tires: sim::Tires::Street,
            drawn: None,
            downhill: false,
            heard: 0,
            slot: 0,
            ride: 0,
            driving: car,
            wants: None,
            lead: 0,
            claimed: protocol::Damage::default(),
            work: 0,
            chatted: 0,
            asked: 0,
            emoted: 0,
            showing: false,
            loud: 0,
            replayed: 0,
            shoved: Vec::new(),
            touched: 0,
            stirred: 0,
            ears: None,
            muted: None,
            knows_muted: false,
            settled: Vec::new(),
            strayed: false,
            bot: None,
        });
        id
    }

    fn view(&self) -> Room {
        let players = self
            .seats
            .iter()
            .map(|s| Player {
                id: s.id,
                who: s.friend,
                name: s.name.clone(),
                color: s.color,
                car: self.car_of(s).index(),
                look: self.look_of(s),
                ready: s.is_ready(),
                connected: s.lost.is_none() && !s.gone,
                away: s.away,
                reading: s.reading,
                suggests: s.suggests,
                playing: s.playing,
                watching: s.watching,
                wins: s.wins,
                slot: s.slot,
                bot: s.bot.is_some(),
                deaths: s.lives.deaths,
                card: s.round.card,
                best: if self.robbery.is_some() { s.loot } else { s.run.finished() },
                points: s.points,
                result: s.result,
            })
            .collect();
        Room {
            code: self.code.clone(),
            name: self.name.clone(),
            locked: !self.password.0.is_empty(),
            host: self.host,
            setup: self.setup,
            phase: self.phase,
            players,
            hear: self.hear,
            seats: self.places(),
            bots: self.bots,
            starts: self.starts,
            green: self.green,
            heist: self.robbery.as_ref().map(|r| r.heist),
            night: self.tonight.as_ref().map(night::Tonight::view),
            table: self.pit.as_ref().map(|p| p.table.clone()),
            poker: self.parlor.as_ref().map(|p| p.table.clone()),
            hole: None,
            settled: Vec::new(),
            slots: self.bunker.plays.clone(),
            dj: self.dj.clone(),
            closes: self.closing,
        }
    }

    /// What is played here, for those who are still looking.
    fn event(&self) -> Event {
        if self.tonight.is_some() && !self.setup.is_downhill() { Event::PARTY } else { self.setup.event() }
    }

    /// What they drive in this match, or in the next one.
    fn car_of(&self, seat: &Seat) -> CarKind {
        match self.phase {
            Phase::Lobby if let Some(car) = self.setup.hands_out() => car,
            Phase::Lobby => seat.car,
            Phase::Between if let Some(car) = self.tonight.as_ref().and_then(|t| t.shows(seat)) => car,
            _ if seat.playing => seat.playing_in,
            _ => seat.car,
        }
    }

    /// Everybody sees the tires that somebody drives on, and not what they have picked for next time. Nobody sees a car
    /// that stands as it can't.
    fn look_of(&self, seat: &Seat) -> Look {
        let mut look = seat.look.clone();
        look.2 = look.2.on(self.car_of(seat));
        if seat.playing && self.phase != Phase::Lobby {
            look.2.tires = seat.tires.index();
        }
        look
    }

    /// Puts somebody's car on the tires that they have picked for it. That has an end when play begins, except where
    /// nothing is at stake. Cars that are handed out come with the usual ones.
    fn fit_tires(&mut self, id: u8, now: u64) {
        let open = match self.phase {
            Phase::Playing { start, .. } => self.setup.is_meet() || tick_at(start, now) < GO_TICK,
            _ => false,
        };
        let carts = self.setup.in_carts();
        if let Some(seat) = self.seat(id).filter(|s| open && s.playing) {
            let theirs = (seat.playing_in == seat.car || carts) && !seat.playing_in.is_bike();
            seat.tires = if theirs { seat.look.2.tires() } else { sim::Tires::Street };
        }
    }

    /// Passes on what somebody said. Everyone, the speaker included, gets all lines
    /// in the order in which they came in here.
    fn say(&mut self, id: u8, say: Say, now: u64) {
        let Some(say) = say.clean() else { return };
        if self.is_muted(id) {
            return;
        }
        let Some(seat) = self.seat(id) else { return };
        let next = seat.chatted.max(now) + CHAT_EVERY;
        if next > now + CHAT_BURST * CHAT_EVERY {
            return seat.outbox.notice(Notice::TooChatty);
        }
        seat.chatted = next;
        let (name, color) = (seat.name.clone(), seat.color);
        self.said = self.said.wrapping_add(1);
        let line = Line { number: self.said, from: id, name, color, say };
        if self.chat.len() >= CHAT_KEPT {
            self.chat.pop_front();
        }
        self.chat.push_back(line.clone());
        let Some(speaker) = self.seats.iter().find(|s| s.id == id) else { return };
        for seat in self.seats.iter().filter(|s| !s.gone && s.lost.is_none() && !apart(s, speaker)) {
            seat.outbox.chat(line.clone());
        }
    }

    /// A line that the owner of the server writes, or the server itself. It is in nobody's seat, and isn't kept.
    fn from_server(&mut self, text: &str) -> Line {
        self.said = self.said.wrapping_add(1);
        let line = Line { number: self.said, from: NOBODY, name: SERVER.into(), color: 0, say: Say::Text(text.into()) };
        debug_assert!(line.is_sane(), "no game would show this: {line:?}");
        line
    }

    /// Whether the owner has turned off their chat and voice. They read why and until when, once.
    fn is_muted(&mut self, id: u8) -> bool {
        let Some(seat) = self.seat(id) else { return false };
        let Some(muted) = seat.muted.clone().filter(|m| m.until > reports::now()) else {
            seat.muted = None;
            return false;
        };
        if !std::mem::replace(&mut seat.knows_muted, true) {
            let line = self.from_server(&muted.says);
            if let Some(seat) = self.seat(id) {
                seat.outbox.chat(line);
            }
        }
        true
    }

    /// What is played here, as a place in `MODES`.
    fn kind(&self) -> usize {
        let road = sim::Road::from_index(self.setup.road);
        let name = if self.setup.is_downhill() {
            "Downhill"
        } else if self.setup.is_party() || self.tonight.is_some() {
            "Party Night"
        } else if road.is_meet() {
            "Car Meet"
        } else if road == sim::Road::CutUp {
            "Cut Up"
        } else if road == sim::Road::PuttPalace {
            "Mini Golf"
        } else {
            match self.setup.mode {
                Mode::Getaway => "Getaway",
                Mode::Race => "Race",
                Mode::Golf => "Golf",
            }
        };
        MODES.iter().position(|m| *m == name).unwrap_or(0)
    }

    /// Writes down what somebody says about another player, once for each of them.
    fn complain(&mut self, id: u8, about: u8, why: Why, reports: &Reports) -> Notice {
        let person = |s: &Seat| Person::new(&s.name, s.friend);
        let Some(by) = self.seats.iter().find(|s| s.id == id && s.bot.is_none()) else { return Notice::NotNow };
        let Some(other) = self.seats.iter().find(|s| s.id == about && s.id != id && s.bot.is_none()) else { return Notice::NotNow };
        if by.told.contains(&about) {
            return Notice::Reported(about);
        }
        // Whose line it is goes by the seat, as two names can look the same. Ready-made phrases say nothing here,
        // and somebody could push out what they wrote with them.
        let mut chat: Vec<_> = self.chat.iter().rev().filter(|l| matches!(l.say, Say::Text(_))).take(reports::LINES).map(|l| {
            reports::Said { name: l.name.clone(), text: l.say.text().into(), theirs: l.from == about }
        }).collect();
        chat.reverse();
        let report = reports::Report {
            number: 0,
            at: reports::now(),
            lobby: self.name.clone(),
            why: why.name().into(),
            about: person(other),
            by: person(by),
            chat,
            road: Some(self.setup.road),
            kind: Some(self.kind() as u8),
            dealt: false,
        };
        if !reports.add(by.from, report) {
            return Notice::TooChatty;
        }
        self.seat(id).expect("found above").told.push(about);
        Notice::Reported(about)
    }

    /// Passes on to the others that somebody waves or dances, or has stopped. Whoever overdoes
    /// it is left out. An end always gets through: there is only one for each start.
    fn emote(&mut self, id: u8, emote: Option<Emote>, now: u64) {
        let playing = matches!(self.phase, Phase::Playing { .. });
        // The winners of an evening are celebrated for as long as anybody looks.
        let ceremony = self.card.as_ref().is_some_and(|c| c.night.is_some());
        let Some(seat) = self.seat(id).filter(|s| playing && s.playing || ceremony && s.reading) else { return };
        if emote.is_some_and(|e| !e.is_known()) || emote.is_none() && !seat.showing {
            return;
        }
        if emote.is_some() {
            let next = seat.emoted.max(now) + EMOTE_EVERY;
            if next > now + EMOTE_BURST * EMOTE_EVERY {
                // On their own screen it takes the place of the loudspeaker all the same.
                seat.loud = 0;
                return;
            }
            seat.emoted = next;
        }
        seat.showing = emote.is_some();
        seat.loud = if emote == Some(protocol::LOUDSPEAKER) { now + u64::from(protocol::LOUD_LASTS) * 1_000_000 } else { 0 };
        let Some(dancer) = self.seats.iter().find(|s| s.id == id) else { return };
        for seat in self.seats.iter().filter(|s| s.id != id && !s.gone && s.lost.is_none() && !apart(s, dancer)) {
            seat.outbox.emote(id, emote);
        }
    }

    /// Nobody is here who plays, or could come back.
    fn is_empty(&self) -> bool {
        self.seats.iter().all(|s| s.gone || s.bot.is_some())
    }

    /// Tells everyone how the room is, unless they know: somebody who says the same again and
    /// again would have it sent to all of them each time.
    fn announce(&mut self) {
        self.late = false;
        let view = self.view();
        debug_assert!(view.is_sane(), "no game could read this: {view:?}");
        let here: Vec<u64> = self.seats.iter().filter(|s| !s.gone && s.lost.is_none()).map(|s| s.connection).collect();
        if self.told.as_ref().is_some_and(|(room, who)| *room == view && *who == here) {
            return;
        }
        self.told = Some((view.clone(), here));
        self.told_at = self.now;
        for seat in self.seats.iter().filter(|s| !s.gone && s.lost.is_none()) {
            // Nobody else hears what somebody holds.
            let hole = self.parlor.as_ref().and_then(|p| p.hole(seat.id));
            seat.outbox.room(Room { hole, settled: seat.settled.clone(), ..view.clone() });
        }
    }

    /// Seats there are for what is played.
    fn places(&self) -> u8 {
        // What a whole evening is made of has none of its own.
        self.capacity.min(self.tonight.as_ref().map_or(self.setup, |t| t.base).seats())
    }

    fn start(&mut self, now: u64) -> Option<Notice> {
        let present = || self.seats.iter().filter(|s| s.is_there());
        if present().count() < self.fewest() {
            return Some(Notice::NeedPlayers);
        }
        // At a meet nobody misses a start.
        if !self.setup.is_meet() && present().any(|s| !s.is_ready() && s.id != self.host) {
            return Some(Notice::NotReady);
        }
        self.begin(now);
        None
    }

    /// Once most people are ready, the host doesn't have to wait for the others.
    fn count_down(&mut self, now: u64) -> Option<Notice> {
        if self.seats.iter().filter(|s| s.is_there()).count() < self.fewest() {
            return Some(Notice::NeedPlayers);
        }
        let people = || self.seats.iter().filter(|s| s.is_there() && s.bot.is_none());
        if people().filter(|s| s.is_ready() || s.id == self.host).count() * 2 <= people().count() {
            return Some(Notice::NotReady);
        }
        self.starts.get_or_insert(now + COUNTDOWN);
        None
    }

    /// The end of that countdown. Returns whether anything changed.
    fn go_at_zero(&mut self, now: u64) -> bool {
        let Some(at) = self.starts else { return false };
        if self.seats.iter().filter(|s| s.is_there()).count() < self.fewest() {
            self.starts = None;
        } else if now >= at {
            self.begin(now);
        } else {
            return false;
        }
        true
    }

    /// Notices who isn't there any more, or again. Returns whether anything changed.
    fn look_around(&mut self, now: u64, config: &Config) -> bool {
        let playing = matches!(self.phase, Phase::Playing { .. });
        let mut changed = std::mem::take(&mut self.stale);
        for seat in self.seats.iter_mut().filter(|s| s.bot.is_none() && !s.gone) {
            let quiet = !seat.ready && now.saturating_sub(seat.touched) >= micros(config.away);
            let away = !(playing && (seat.playing || seat.watching)) && (quiet || seat.lost.is_some_and(|t| now.saturating_sub(t) >= MISSED));
            changed |= seat.away != away;
            seat.away = away;
        }
        changed | self.let_in(now)
    }

    /// Tells everybody how good the connections are, once that has changed.
    fn weigh_signals(&mut self, now: u64) {
        if now.saturating_sub(self.weighed) < WEIGHED {
            return;
        }
        self.weighed = now;
        let here = |s: &&mut Seat| s.bot.is_none() && !s.gone && s.lost.is_none();
        let signals: Vec<(u8, Signal)> = self.seats.iter_mut().filter(here).filter_map(|s| Some((s.id, s.answers.judge(now)?))).collect();
        if signals != self.signals {
            self.seats.iter_mut().filter(here).for_each(|s| s.outbox.signals(signals.clone()));
            self.signals = signals;
        }
    }

    /// Asks somebody to go, and doesn't let them in again for a while.
    fn remove(&mut self, id: u8, now: u64) -> Option<Notice> {
        let Some(seat) = self.seats.iter().find(|s| s.id == id && s.bot.is_none() && !s.gone) else { return Some(Notice::NotNow) };
        // Others in the same house can stay, and come back.
        let shared = self.seats.iter().any(|s| s.id != id && s.bot.is_none() && !s.gone && s.from == seat.from);
        self.barred.retain(|b| b.until > now);
        let again = self.barred.iter().any(|b| b.home == seat.from);
        let from = (!shared || seat.friend.is_none() || again).then_some(seat.from);
        if self.barred.len() >= MOST_BARRED {
            self.barred.remove(0);
        }
        self.barred.push(Barred { who: seat.friend, from, home: seat.from, until: now + BARRED });
        seat.outbox.close(Refusal::LetGo);
        if let (Some(step), Some(parlor)) = (self.step_now(), &mut self.parlor) {
            parlor.play_for(id, step);
        }
        self.leave(id, now);
        None
    }

    fn begin(&mut self, now: u64) {
        self.open_evening();
        self.robbery = self.setup.is_getaway().then(chase::Robbery::default);
        // A whole evening and all rounds of a getaway are one match.
        if let (true, Some(reports)) = (self.set_off(now), &self.reports) {
            reports.played(self.kind());
        }
    }

    /// A match, one event of an evening, or one round of Getaway. False if there is none left.
    fn set_off(&mut self, now: u64) -> bool {
        // Before anybody who only waits counts as playing, or they would be on the card of a match that is over.
        if self.had_all_rounds() {
            return false;
        }
        self.starts = None;
        let evening = self.tonight.is_some();
        for seat in &mut self.seats {
            // An evening waits for nobody, but keeps a place for those who may be back in a moment.
            (seat.playing, seat.watching) = (!seat.away || evening && seat.lost.is_some(), false);
        }
        if !self.next_robber() {
            return false;
        }
        self.matches += 1;
        let mut traffic = Traffic::new(&self.setup);
        // A meet has been going on for a while when the first ones come, so there is no introduction and no countdown.
        let start = if self.setup.is_meet() { now.saturating_sub(BEFORE_GO) } else { now + LEAD };
        let begins = tick_at(start, now);
        self.phase = Phase::Playing { number: self.matches, start, deadline: None };
        let (road, getaway) = (sim::Road::from_index(self.setup.road), self.setup.is_getaway());
        self.card = None;
        for seat in &mut self.seats {
            seat.outbox.new_match();
            seat.shoved.clear();
            seat.trail.clear();
            (seat.stirred, seat.loud) = (now, 0);
            (seat.reading, seat.showing, seat.suggests, seat.result) = (false, false, None, None);
        }
        let hill = self.setup.is_downhill();
        if hill {
            // For those who came late.
            self.draw_cars();
        }
        let cars: Vec<CarKind> = self.seats.iter().map(|s| self.car_for(s)).collect();
        let order = self.order();
        for (seat, car) in self.seats.iter_mut().zip(cars).filter(|s| s.0.playing) {
            let slot = order.iter().position(|id| *id == seat.id).unwrap_or(0);
            (seat.playing_in, seat.downhill) = (car, hill);
            let world = sim::World::new(0, 1000.0);
            let world = if getaway { world.with_chase_on(road, protocol::NOBODY) } else { world.with_road(road) };
            let car = world.with_car(seat.playing_in).with_slot(slot).car;
            if slot < sim::PLAYERS {
                traffic = traffic.with_player(slot, seat.playing_in, seat.color as u32);
                (seat.slot, seat.ride) = (slot as u8, traffic.own(slot));
            }
            (seat.driving, seat.wants, seat.lead) = (seat.playing_in, None, 0);
            (seat.claimed, seat.work) = (protocol::Damage::default(), 0);
            seat.last = State {
                tick: begins,
                ride: seat.ride,
                damage: protocol::Damage::default(),
                deaths: 0,
                run: protocol::Run::default(),
                gaze: protocol::Gaze::default(),
                body: Body::Driving(Car::of(&car, 0.0, 0.0)),
            };
            let ball = protocol::Ball::of(&sim::Ball::resting_at(car.x, 0.0));
            seat.ball = Report { ball, ..Report::default() };
            (seat.ball_lead, seat.hit_by) = (0, None);
            seat.strikes = 0;
            (seat.seen, seat.drove, seat.counts) = (0, vec![seat.playing_in], false);
            (seat.lives, seat.fell, seat.strayed) = (Lives::default(), 0, false);
            // The steps count from the beginning again.
            (seat.delay, seat.idle, seat.pushed, seat.punched) = (Delay::default(), begins, begins, 0);
            // An evening goes from one event to the next without the lobby, and nobody takes a run of Cut Up along.
            (seat.run, seat.around) = Default::default();
        }
        for id in self.seats.iter().map(|s| s.id).collect::<Vec<_>>() {
            self.fit_tires(id, now);
        }
        self.contact = Contact::default();
        self.traffic = Some(traffic);
        self.first_tee();
        self.first_run();
        true
    }

    /// As good as new, for when everyone has left.
    fn reset(&mut self) {
        self.seats.clear();
        (self.fresh, self.told) = (true, None);
        self.chat.clear();
        self.barred.clear();
        self.wins.clear();
        self.signals.clear();
        self.ranked.clear();
        (self.starts, self.card, self.tonight) = (None, None, None);
        self.lobby();
        if let Some(p) = &self.preset {
            self.setup = Setup { mode: p.mode, road: p.road, seed: new_seed(), density: p.density, damage: p.damage, weather: p.weather, contact: p.contact, balls: p.balls, carts: p.carts, evening: p.evening, silly: None, begins: 0, aim_line: p.aim_line }.tidy();
            self.hear = p.hear;
            self.bots = p.bots;
        }
    }

    /// Does what a host would do. Two players or more who are all ready start a match,
    /// from the lobby or from the results. Nobody starts alone: whoever comes next
    /// would have to wait for the whole match. Returns whether anything changed.
    fn run_itself(&mut self, now: u64, config: &Config, agency: &mut Agency) -> bool {
        let before = (self.starts, self.phase, self.seats.len());
        if self.is_busy() {
            return false;
        }
        // Somebody who went away would keep everyone from playing.
        let away: Vec<u8> = self
            .seats
            .iter()
            .filter(|s| !s.gone && s.bot.is_none() && now.saturating_sub(s.touched) >= micros(config.away))
            .map(|s| s.id)
            .collect();
        for id in away {
            if let Some(seat) = self.seat(id) {
                seat.outbox.close(Refusal::Idle);
            }
            self.leave(id, now);
        }
        let mut present = self.seats.iter().filter(|s| !s.gone && s.lost.is_none());
        let anyone = present.clone().any(|s| s.bot.is_none());
        let ready = anyone && present.clone().count() >= self.fewest() && present.all(Seat::is_ready);
        self.starts = ready.then(|| self.starts.unwrap_or(now + micros(config.countdown)));
        if self.starts.is_some_and(|at| now >= at) {
            self.staff(agency);
            self.setup.seed = new_seed();
            self.begin(now);
            // Next time everyone has to say so again.
            self.seats.iter_mut().for_each(|s| s.ready = false);
        }
        before != (self.starts, self.phase, self.seats.len())
    }

    fn lobby(&mut self) {
        self.phase = Phase::Lobby;
        self.closing = false;
        self.traffic = None;
        (self.green, self.robbery) = (None, None);
        // The next meet has a clock of its own.
        (self.pit, self.parlor, self.bunker) = (None, None, slots::Bunker::default());
        self.dj = None;
        self.seats.retain(|s| !s.gone);
        for seat in &mut self.seats {
            seat.ready = false;
            (seat.playing, seat.watching) = (false, false);
            seat.result = None;
            seat.loot = 0;
            seat.round = putt::Round::default();
            (seat.run, seat.around) = Default::default();
        }
    }

    fn leave(&mut self, id: u8, now: u64) {
        let playing = matches!(self.phase, Phase::Playing { .. });
        // Only once, even if the seat stays on the scorecard.
        let Some(at) = self.seats.iter().position(|s| s.id == id && !s.gone) else { return };
        if let Seat { friend: Some(who), wins: wins @ 1.., .. } = self.seats[at] {
            // They may be back already, in another seat.
            match self.seats.iter_mut().find(|s| s.id != id && !s.gone && s.friend == Some(who)) {
                Some(back) => back.wins = back.wins.saturating_add(wins),
                None => self.keep_wins(who, wins),
            }
        }
        // Whoever was only getting into something leaves it to the others.
        if let (Some(vehicle), Some(traffic)) = (self.seats[at].wants.take(), &mut self.traffic) {
            traffic.let_be(vehicle, self.seats[at].slot);
        }
        let shared = self.shares_car(id);
        if playing && self.seats[at].playing && !self.setup.is_meet() {
            // Keep them on the scorecard.
            self.seats[at].gone = true;
            if let Some(ears) = self.seats[at].ears.take() {
                ears.close();
            }
            if let Phase::Playing { start, .. } = self.phase {
                self.seats[at].give_up(tick_at(start, now));
            }
        } else {
            let seat = self.seats.remove(at);
            let mut news = Vec::new();
            if let Some(traffic) = self.traffic.as_mut().filter(|_| playing && seat.playing) {
                // Somebody else's car stays behind.
                if seat.sits() && !shared && seat.ride != traffic.own(seat.slot.into()) && let Some(body) = seat.stopped(traffic.road()) {
                    news.extend(traffic.abandon(seat.ride, body, seat.last.damage.0));
                    if let Some((y, rise, tilt)) = seat.tumbles(traffic.road(), seat.last.tick) {
                        news.extend(traffic.leave_tumbling(seat.ride, y, rise, tilt));
                    }
                }
            }
            self.tell(&news);
            self.keep_points(seat.friend, seat.points);
        }
        if self.host == id {
            // The connected player who has been here longest, or else anyone.
            let here = |s: &&Seat| !s.gone && s.lost.is_none() && s.bot.is_none();
            let next = self.seats.iter().find(here).or(self.seats.iter().find(|s| !s.gone && s.bot.is_none()));
            if let Some(next) = next {
                self.host = next.id;
            }
        }
        self.end_if_done();
    }

    fn keep_wins(&mut self, who: Who, wins: u8) {
        if self.wins.len() >= MOST_WINS {
            self.wins.remove(0);
        }
        self.wins.push((who, wins));
    }

    /// Whoever hears of everything in the match: those in it, and those who watch.
    fn audience(&self) -> impl Iterator<Item = &Seat> {
        self.seats.iter().filter(|s| (s.playing || s.watching) && !s.gone && s.lost.is_none())
    }

    /// Everyone in the match who is there to hear about it.
    fn players(&self) -> impl Iterator<Item = &Seat> {
        self.seats.iter().filter(|s| s.playing && !s.gone && s.lost.is_none())
    }

    fn tell(&self, news: &[News]) {
        self.audience().for_each(|s| s.outbox.moves(news));
    }

    /// Everything a player missed while they were away.
    fn catch_up(&mut self, id: u8) {
        if let (Some(card), Some(seat)) = (&self.card, self.seats.iter().find(|s| s.id == id && s.reading)) {
            seat.outbox.results(card.clone());
        }
        let Some(seat) = self.seats.iter().find(|s| s.id == id && (s.playing || s.watching)) else { return };
        if seat.watching && self.setup.is_cut_up() {
            self.seats.iter().filter_map(|s| s.around.as_deref()).for_each(|around| seat.outbox.moves(&around.all()));
        }
        let Some(traffic) = seat.around.as_deref().or(self.traffic.as_ref()) else { return };
        seat.outbox.moves(&traffic.all());
        for other in self.seats.iter().filter(|s| s.playing && (s.result.is_none() || s.lives.is_out() && !s.gone)) {
            if self.setup.mode == Mode::Golf && other.result.is_none() {
                seat.outbox.ball(other.id, other.ball);
            }
            if other.id != id {
                seat.outbox.state(other.id, other.last);
            }
        }
        seat.outbox.heard(seat.heard);
        self.chase_so_far().into_iter().for_each(|p| seat.outbox.pursuit(p));
    }

    fn drive_traffic(&mut self, now: u64) {
        let Phase::Playing { start, .. } = self.phase else {
            self.traffic = None;
            return;
        };
        let tick = tick_at(start, now);
        if self.setup.is_cut_up() {
            self.drive_highway(tick);
        } else {
            let Some(mut traffic) = self.traffic.take() else { return };
            let cars = self.seats.iter().filter_map(|s| s.obstacle(traffic.road(), tick)).collect();
            traffic.busy(self.seats.iter().filter(|s| s.playing && !s.gone).filter_map(Seat::busy));
            self.tell(&traffic.advance(tick, cars));
            self.traffic = Some(traffic);
            self.referee(tick);
            self.offer_seats();
        }
        // Elsewhere anybody can hit any ball.
        if self.setup.contact || self.setup.is_putt() && self.setup.balls {
            self.who_is_solid(tick);
        }
    }

    /// Tells everyone whose cars they can touch.
    fn who_is_solid(&mut self, tick: u32) {
        let road = sim::Road::from_index(self.setup.road);
        let mut all: Vec<_> = self.seats.iter_mut().filter(|s| s.playing).map(|s| {
            let there = s.lost.is_none() && !s.gone && s.result.is_none() && s.lives.is_alive() && s.sits() && !s.is_watching() && !s.run.is_over();
            crate::contact::Party {
                id: s.id,
                slot: s.slot,
                body: s.body(road, tick).filter(|_| there),
                last: s.last.tick,
                whole: s.idle,
                delay: &mut s.delay,
            }
        }).collect();
        let Some(told) = self.contact.look(tick, road, self.setup.contact, &mut all) else { return };
        for told in told {
            let Some(seat) = self.seat(told.id) else { continue };
            seat.outbox.solid(told.solid, told.quick);
            if told.beside {
                seat.pushed = tick + PUSHED;
            }
        }
    }

    /// A player's car ran into another player's.
    fn bump(&mut self, id: u8, bump: &Bump, now: u32) -> Result<(), Refusal> {
        let road = sim::Road::from_index(self.setup.road);
        let body = |id: u8| {
            let seat = self.seats.iter().find(|s| s.id == id && s.playing && s.result.is_none() && matches!(s.last.body, Body::Driving(_) | Body::OnFoot(_)))?;
            // Not further ahead than we can guess.
            (bump.tick.saturating_sub(seat.last.tick) < TICK_RATE).then(|| seat.body(road, bump.tick)).flatten()
        };
        let (Some(me), Some(mut them)) = (body(id), body(bump.with)) else { return Ok(()) };
        // They may be a lap apart and still touch.
        (them.x, them.s) = road.near(them.x, them.s, me.s);
        if !self.setup.contact || id == bump.with {
            return Ok(());
        }
        let on_foot = |id: u8| self.seats.iter().any(|s| s.id == id && matches!(s.last.body, Body::OnFoot(_)));
        if on_foot(id) {
            // With a fist. Whoever sits in a car feels nothing of it.
            let near = (me.x - them.x).hypot(me.s - them.s) < sim::PUNCH_REACH;
            let on_time = bump.tick <= now + EARLY_TICKS && bump.tick + TOO_LATE >= now;
            let plays = self.pit.as_ref().is_some_and(|p| p.table.chair_of(bump.with).is_some())
                || self.parlor.as_ref().is_some_and(|p| p.table.seat_of(bump.with).is_some())
                || self.bunker.plays.iter().any(|p| p.player == bump.with);
            let fists = near && on_time && on_foot(bump.with) && !plays && !self.is_putt();
            let Some(seat) = self.seat(id).filter(|s| fists && bump.tick >= s.punched + sim::PUNCH_EVERY) else { return Ok(()) };
            seat.punched = bump.tick;
            if let Some(seat) = self.seat(bump.with) {
                seat.outbox.bump(Bump { with: id, ..*bump });
            }
            return Ok(());
        }
        // Whoever gets run over says so themselves.
        if on_foot(bump.with) {
            return Ok(());
        }
        match self.contact.hit(id, bump, now, &me, &them) {
            Ruling::Nothing => return Ok(()),
            Ruling::Impossible => return self.seat(id).map_or(Ok(()), Seat::strike),
            Ruling::Counts => {}
        }
        self.knocked(id, bump);
        for seat in self.seats.iter_mut().filter(|s| s.id == id || s.id == bump.with) {
            seat.pushed = bump.tick + PUSHED;
            if seat.id == bump.with {
                seat.outbox.bump(Bump { with: id, ..*bump });
            }
        }
        Ok(())
    }

    fn play(&mut self, id: u8, play: Play, now: u64) -> Result<(), Refusal> {
        let Phase::Playing { start, .. } = self.phase else { return Ok(()) };
        let tick = tick_at(start, now);
        let Some(seat) = self.seat(id).filter(|s| s.playing) else { return Ok(()) };
        // About the round before this one, as they haven't heard yet that it is over. That is nobody's fault, however long
        // their line was stuck: all of it comes before their first word about this one.
        let unheard = seat.trail.is_empty();
        let is_old = |at: u32| unheard && at > tick.saturating_add(EARLY_TICKS);
        let before = seat.heard;
        let mut heard = before;
        let fresh = |mark: u16| (mark.wrapping_sub(before) as i16) > 0;
        let shoves: Vec<_> = play.shoves.iter().filter(|s| fresh(s.mark)).collect();
        let hits: Vec<_> = play.hits.iter().filter(|h| fresh(h.mark)).collect();
        // First, since then we still know how fast they were before it.
        for (mark, bump) in play.bumps.iter().filter(|b| fresh(b.0)) {
            heard = if (mark.wrapping_sub(heard) as i16) > 0 { *mark } else { heard };
            self.bump(id, bump, tick)?;
        }
        if let Some(state) = play.state.filter(|s| !is_old(s.tick) && self.catches_up(id, s.tick)) {
            self.state(id, state, tick)?;
        }
        if let Some(ball) = play.ball.filter(|b| !is_old(b.tick) && self.catches_up(id, b.tick)) {
            self.ball(id, ball, tick)?;
        }
        if shoves.is_empty() && hits.is_empty() {
            if let Some(seat) = self.seat(id).filter(|s| s.heard != heard) {
                seat.heard = heard;
                seat.outbox.heard(heard);
            }
            return Ok(());
        }
        let mut later = |mark: u16| {
            if (mark.wrapping_sub(heard) as i16) > 0 {
                heard = mark;
            }
        };
        self.drive_traffic(now);
        for shove in shoves {
            later(shove.mark);
            self.shove(id, shove, tick);
        }
        for hit in hits {
            later(hit.mark);
            self.hit(id, hit, tick);
        }
        if let Some(seat) = self.seat(id) {
            seat.heard = heard;
            seat.outbox.heard(heard);
        }
        Ok(())
    }

    fn shove(&mut self, id: u8, shove: &protocol::Shove, tick: u32) {
        if self.setup.is_cut_up() {
            return self.shove_on_highway(id, shove, tick);
        }
        let (now, road) = (self.now, sim::Road::from_index(self.setup.road));
        let Some(seat) = self.seats.iter_mut().find(|s| s.id == id) else { return };
        let Some(traffic) = &mut self.traffic else { return };
        let able = seat.result.is_none() && seat.sat(shove.tick) && seat.near(road, shove.loose.s, shove.tick) && seat.may_shove(shove, tick, now);
        // A vehicle far from the car is pushed by nobody, so only say how it is.
        let far = protocol::Shove { tick: 0, ..*shove };
        let (taken, news) = traffic.shove(if able { shove } else { &far });
        if taken {
            seat.note_shove(shove, tick);
        }
        let Some(news) = news else { return };
        if taken {
            self.tell(&[news]);
        } else {
            seat.outbox.moves(&[news]);
        }
    }

    fn state(&mut self, id: u8, mut state: State, now: u32) -> Result<(), Refusal> {
        if self.setup.is_cut_up() {
            return self.run(id, state, now);
        }
        state.run = protocol::Run::default();
        let clock = self.now;
        let road = sim::Road::from_index(self.setup.road);
        // Where nothing breaks, nobody dies either, and neither at a meet.
        let deadly = self.setup.damage != Harm::Off.index() && !self.setup.is_getaway() && !self.setup.is_meet();
        let is_putt = self.is_putt();
        let hole = self.setup.mode == Mode::Golf && !is_putt;
        let pushed = self.pushed_along(id, &state);
        let Some(seat) = self.seat(id) else { return Ok(()) };
        let before = seat.strikes;
        let done = seat.result.is_some() && !seat.lives.is_out();
        // Between two holes nobody drives.
        if is_putt && (seat.is_aside(state.tick) && matches!(state.body, Body::Driving(_)) || !putt::is_on(seat.round.hole, state.position())) {
            return seat.strike();
        }
        let Some((lives, back)) = seat.lives.after(seat.last.tick, &state).filter(|l| !done || l.0.is_alive()) else {
            return if seat.lives.is_unheard(&state) { Ok(()) } else { seat.strike() };
        };
        if !done && deadly && !is_putt && state.tick > seat.pushed && is_deadly(&seat.last, &state) && seat.believes(&state, now, road, hole, pushed) {
            // They will hear of it with the room. What they hit there still counts.
            seat.lives.die(state.tick);
            seat.leaves_trail(&state);
            self.announce();
            return Ok(());
        }
        if let Body::Ghost(protocol::Haunt { on: Some(vehicle), foot, .. }) = state.body
            && !self.goes_by(id, vehicle, &foot, state.tick)
        {
            // It may have gone elsewhere since they got on, so nobody is to blame, and neither when they are back from there.
            self.seat(id).into_iter().for_each(|s| s.strayed = true);
            return Ok(());
        }
        if let Body::OnFoot(foot) = state.body && let Some(vehicle) = foot.rides() && !self.rides_along(id, vehicle, &foot, state.tick) {
            // The driver may have gone or have no seat any more, which they are about to hear.
            return Ok(());
        }
        let seat = self.seat(id).expect("found above");
        let put_back = is_putt && seat.is_put_back(&state, now);
        let fine = if back { seat.comes_back(&state, now, road) } else { put_back || seat.believes(&state, now, road, hole, pushed) };
        if !fine || !self.changes_places(id, &mut state, back) {
            let seat = self.seat(id).expect("found above");
            return seat.strike();
        }
        let seat = self.seat(id).expect("found above");
        if let Body::Driving(car) = &mut state.body {
            car.flags &= BOOSTING | CRASHED | HORN | SIREN;
            if seat.driving != CarKind::Police {
                car.flags &= !SIREN;
            }
        }
        if stands(&seat.last.body) != stands(&state.body) {
            seat.stirred = clock;
        }
        // Of a longer silence only this much counts as seen.
        seat.seen += (driven_for(seat.last.tick, state.tick) as u32).min(TOO_LATE);
        seat.leaves_trail(&state);
        (seat.last, seat.strayed) = (state, false);
        if seat.sits() && !seat.drove.contains(&seat.driving) {
            seat.drove.push(seat.driving);
        }
        seat.note_putt(false);
        seat.delay.hear(state.tick, now);
        if !matches!(state.body, Body::Driving(car) if car.flags & CRASHED == 0) {
            seat.idle = state.tick;
        }
        let kicked = seat.strikes > MAX_STRIKES.max(before);
        let changed = seat.lives.deaths != lives.deaths;
        seat.lives = lives;
        let out = lives.is_out() && matches!(lives.life, Life::Ghost(_)) && seat.result.is_none();
        if out {
            seat.give_up(state.tick);
            self.end_if_done();
        }
        self.audience().filter(|s| s.id != id).for_each(|s| s.outbox.state(id, state));
        if changed || out {
            self.announce();
        }
        if kicked { Err(Refusal::Kicked) } else { Ok(()) }
    }

    /// Whether a player other than `id` drives this vehicle.
    fn is_driven(&self, id: u8, vehicle: u16) -> bool {
        self.players().any(|s| s.id != id && s.sits() && s.ride == vehicle)
    }

    /// Whether somebody else sits in the car that this player sits in. See `let_in`.
    fn shares_car(&self, id: u8) -> bool {
        let ride = self.seats.iter().find(|s| s.id == id && s.playing && s.sits()).map(|s| s.ride);
        self.seats.iter().any(|s| s.id != id && s.playing && !s.gone && s.sits() && Some(s.ride) == ride)
    }

    /// Whether a ghost can be riding on something there.
    fn goes_by(&self, id: u8, vehicle: u16, ghost: &protocol::Foot, tick: u32) -> bool {
        let Some(traffic) = &self.traffic else { return false };
        let driver = self.players().find(|s| s.id != id && s.sits() && s.ride == vehicle);
        let body = driver.map_or_else(|| traffic.place(vehicle), |s| s.body(traffic.road(), tick));
        body.is_some_and(|b| (b.s - ghost.s as f32 / 100.0).abs() < GOES_BY)
    }

    /// How fast somebody on foot can go because a car pushes them along, in cm/s. It only knocks them over if it is much
    /// faster than they are, so whoever runs in front of one, or has just got up, gets as fast as it is.
    fn pushed_along(&self, id: u8, state: &State) -> i64 {
        let (Body::OnFoot(foot), Some(traffic)) = (state.body, &self.traffic) else { return 0 };
        if foot.pace() <= foot.limit(0) {
            return 0;
        }
        let who = foot.walker();
        let cars = self.players().filter(|p| p.id != id && p.sits()).filter_map(|p| p.body(traffic.road(), state.tick));
        let pushes = |b: &sim::Body| who.gap(b) < TOUCHES && b.vx * who.vx + b.vs * who.vs > 0.0;
        // They may run across its way at the same time.
        let fast = cars.chain(traffic.bodies()).filter(pushes).map(|b| b.vx.hypot(b.vs).hypot(sim::RUN) + 1.0);
        (fast.fold(0.0, f32::max) * 100.0) as i64
    }

    /// The cars that wait for those who are ghosts now: their own, or if somebody drives
    /// that one, that player's instead, and so on. See `sim::World`.
    fn kept(&self) -> Vec<u16> {
        let Some(traffic) = &self.traffic else { return Vec::new() };
        let dead = self.players().filter(|s| !s.lives.is_alive() && !s.lives.is_out());
        dead.map(|s| {
            let mut car = traffic.own(s.slot as usize);
            for _ in 0..sim::PLAYERS {
                let Some(d) = self.players().find(|d| d.id != s.id && d.sits() && d.ride == car) else { break };
                car = traffic.own(d.slot as usize);
            }
            car
        })
        .collect()
    }

    /// Works out what a player's getting out, wanting in and driving off means for the
    /// vehicle. False if they can't have done that.
    fn changes_places(&mut self, id: u8, state: &mut State, back: bool) -> bool {
        let kept = self.kept();
        let taken = back && self.is_driven(id, state.ride);
        let shared = self.shares_car(id);
        let Some(seat) = self.seats.iter_mut().find(|s| s.id == id) else { return false };
        let Some(traffic) = &mut self.traffic else { return true };
        // Where nothing breaks, nothing is broken.
        let unbreakable = self.setup.damage == Harm::Off.index();
        // A new car is whole, and they have it before we hear that they want one. There is nothing to win with it.
        let believed = self.setup.is_meet();
        if unbreakable && !state.damage.0.is_whole() {
            seat.strikes += 1;
            state.damage = Default::default();
        }
        let mut news = Vec::new();
        let mut only = None;
        if back {
            // One of the cars that players brought, as good as new.
            let own = (0..sim::PLAYERS).any(|slot| traffic.own(slot) == state.ride);
            let Some(kind) = traffic.kind(state.ride).filter(|_| own && !taken) else { return false };
            if seat.sits() && seat.ride != state.ride && let Some(body) = seat.stopped(traffic.road()) {
                news.extend(traffic.abandon(seat.ride, body, seat.last.damage.0));
            }
            news.push(traffic.drive_off(state.ride));
            (seat.ride, seat.driving, seat.wants, seat.lead) = (state.ride, kind, None, 0);
            (seat.claimed, seat.last.damage) = Default::default();
            if let Body::OnFoot(foot) = state.body {
                // Out of it again already.
                let car = Car { x: foot.x, s: foot.s, yaw: foot.yaw, ..Car::default() };
                seat.last.body = Body::Driving(car);
            }
        }
        match (seat.sits() || back, state.body) {
            (sat, Body::Dying(..) | Body::Ghost(_)) => {
                state.ride = seat.ride;
                if !sat {
                    state.damage = seat.last.damage;
                } else {
                    seat.own_up(state, seat.last.damage.0);
                    seat.fell = state.tick;
                    let last = seat.stopped(traffic.road());
                    // What they say about it, if that can be.
                    let told = last.and_then(|last| {
                        let Body::Dying(_, wreck) = state.body else { return None };
                        let b = wreck.body(last);
                        let sane = (b.s - last.s).abs() < 40.0
                            && b.vx.abs().max(b.vs.abs()) < MAX_CAR_SPEED as f32 / 100.0
                            && b.spin.abs() < 32.0
                            && on_course(traffic.road(), wreck.x, wreck.s);
                        sane.then_some(b)
                    });
                    if let Some(body) = told.or(last) {
                        news.extend(traffic.abandon(seat.ride, body, state.damage.0));
                        let lies = seat.tumbles(traffic.road(), state.tick);
                        let lies = match (told, state.body) {
                            (Some(_), Body::Dying(_, wreck)) => wreck.air.filter(|_| traffic.road().tumbles()).and_then(|a| seat.flies(a)),
                            _ => lies,
                        };
                        if let Some((y, rise, tilt)) = lies {
                            news.extend(traffic.leave_tumbling(seat.ride, y, rise, tilt));
                        }
                    }
                }
                if let Some(old) = seat.wants.take() {
                    traffic.let_be(old, seat.slot);
                }
            }
            (true, Body::Driving(_)) if state.ride != seat.ride => return false,
            (true, Body::Driving(car)) => {
                let before = seat.last.damage;
                // Nobody crashes without a dent, apart from into the hole, or a pit.
                let crashed = |b: &Body| matches!(b, Body::Driving(c) if c.flags & CRASHED != 0);
                let hole = (car.s as i64 - COURSE_LENGTH as i64 * 100).abs() < 15_00 || self.setup.is_putt();
                let dented = unbreakable || believed || state.damage != before || Part::ALL.iter().any(|p| before.0.level(*p) == WORST);
                if crashed(&state.body) && !crashed(&seat.last.body) && !dented && !hole {
                    seat.strikes += 1;
                }
                if believed {
                    seat.claimed = state.damage;
                } else {
                    seat.own_up(state, before.0);
                }
            }
            (false, Body::Driving(_)) => {
                // Only in what we let them have, and nobody can take that from them.
                let kind = traffic.kind(state.ride);
                let Some(kind) = kind.filter(|_| traffic.keeper(state.ride) == Some(seat.slot)) else {
                    return false;
                };
                seat.own_up(state, traffic.damage(state.ride).unwrap_or_default());
                (seat.ride, seat.driving, seat.wants, seat.lead) = (state.ride, kind, None, 0);
                news.push(traffic.drive_off(state.ride));
            }
            (sat, Body::OnFoot(foot)) => {
                state.ride = seat.ride;
                if sat {
                    if believed {
                        seat.claimed = state.damage;
                    } else {
                        seat.own_up(state, seat.last.damage.0);
                    }
                    seat.work = 0;
                    if !seat.is_watching() && let Some(body) = seat.body(traffic.road(), state.tick) {
                        news.extend(traffic.abandon(seat.ride, body, state.damage.0));
                        if let Some((y, rise, tilt)) = seat.tumbles(traffic.road(), state.tick) {
                            news.extend(traffic.leave_tumbling(seat.ride, y, rise, tilt));
                        }
                        if let Some(how) = seat.leans(traffic.road(), state.tick) {
                            news.extend(traffic.leave_leaning(seat.ride, how));
                        }
                    }
                } else {
                    news.extend(seat.repair(traffic, state, foot, believed));
                }
                let wants = if let Act::Entering(vehicle) = foot.act { Some(vehicle).filter(|_| !seat.is_watching()) } else { None };
                if let Some(old) = seat.wants.filter(|_| seat.wants != wants) {
                    traffic.let_be(old, seat.slot);
                }
                let asked = seat.wants == wants;
                seat.wants = wants;
                if let Some(vehicle) = wants.filter(|v| traffic.keeper(*v) != Some(seat.slot)) {
                    let free = !kept.contains(&vehicle);
                    let (got, now) = if free { traffic.grab(vehicle, seat.slot, &foot.walker()) } else { (false, None) };
                    if got {
                        news.extend(now);
                    } else if !asked {
                        only = now;
                    }
                }
            }
        }
        if shared && !matches!(state.body, Body::Driving(_)) {
            // The other one drives on in it, so nothing is left standing here.
            news.push(traffic.drive_off(seat.ride));
        }
        if let Some(now) = only {
            seat.outbox.moves(&[now]);
        }
        if !news.is_empty() {
            self.tell(&news);
        }
        true
    }

    /// A player says where their own ball is.
    fn ball(&mut self, id: u8, report: Report, now: u32) -> Result<(), Refusal> {
        let golf = self.setup.mode == Mode::Golf;
        let road = sim::Road::from_index(self.setup.road);
        let is_putt = self.is_putt();
        let Some(seat) = self.seat(id).filter(|s| s.result.is_none()) else { return Ok(()) };
        // They haven't heard yet that somebody hit it, or are a moment behind that.
        let old = report.number != seat.ball.number || report.tick <= seat.ball.tick;
        // And no ball moves before the start.
        if golf && (old || report.tick < GO_TICK) {
            return Ok(());
        }
        let steps = driven_for(seat.ball.tick, report.tick);
        let moved = (report.ball.s as i64 - seat.ball.ball.s as i64).abs();
        // One that is lost on the putting course is back where it was hit from.
        // Small steps too far add up here as well.
        let lead = (seat.ball_lead + moved - flown(&seat.ball.ball, &report.ball, steps, road)).max(0);
        let reaches = if is_putt { seat.may_putt(&report) } else { lead <= 20_00 };
        if !golf
            || report.tick > now.saturating_add(EARLY_TICKS)
            || report.strokes < seat.ball.strokes
            || !ball_in_bounds(&report.ball, road)
            || !reaches
        {
            return seat.strike();
        }
        // Ghosts can't hit it, but the last hit before that may only be heard now.
        let late = matches!(seat.lives.life, Life::Ghost(since) if report.tick > since.saturating_add(TOO_LATE));
        if report.strokes > seat.ball.strokes && late && !seat.lives.may_play(report.tick) {
            return seat.strike();
        }
        let struck = report.strokes > seat.ball.strokes;
        if struck {
            seat.hit_by = None;
        }
        seat.ball = report;
        seat.ball_lead = if is_putt { 0 } else { lead };
        seat.note_putt(struck);
        self.audience().filter(|s| s.id != id).for_each(|s| s.outbox.ball(id, report));
        Ok(())
    }

    /// Somebody hit another player's ball. Whoever got to it first counts: a hit
    /// on a ball that had already been sent elsewhere is undone.
    fn hit(&mut self, id: u8, hit: &Hit, now: u32) {
        let golf = self.setup.mode == Mode::Golf;
        let road = sim::Road::from_index(self.setup.road);
        let (ball, tick) = (&hit.report.ball, hit.report.tick);
        let on_time = tick <= now.saturating_add(EARLY_TICKS) && tick + TOO_LATE >= now && tick >= GO_TICK;
        // On the putting course balls hit each other as well, and both players' news has to be quick.
        let is_putt = self.is_putt();
        let able = self.seats.iter().any(|s| {
            let close = if is_putt { !s.is_watching() && putt::reaches(s, &hit.report) } else { s.sat(tick) && s.near(road, ball.s, tick) };
            s.id == id && s.result.is_none() && close
        });
        let allowed = self.setup.balls && (!is_putt || self.contact.were_quick(id, hit.owner, now));
        let Some(owner) = self.seat(hit.owner).filter(|s| s.playing && s.result.is_none()) else {
            return;
        };
        let known = hit.report.strokes == owner.ball.strokes
            && (hit.report.number == owner.ball.number || owner.hit_by == Some(id));
        let apart = is_putt && (owner.is_watching() || tick < owner.ball.tick.saturating_sub(TOO_LATE) || !putt::is_on(owner.round.hole, ball.s));
        // Whoever hits it can only find it where it can have got to.
        let there = if is_putt {
            putt::rolls_to(&owner.ball, &hit.report)
        } else {
            let steps = tick.abs_diff(owner.ball_since(tick)).into();
            i64::from(ball.s.abs_diff(owner.ball.ball.s)) <= flown(&owner.ball.ball, ball, steps, road) + 50_00
        };
        let fair = golf && allowed && !apart && there && id != hit.owner && !owner.ball.ball.teed && !ball.teed;
        if !(able && on_time && known && fair && ball_in_bounds(ball, road)) {
            let truth = owner.ball;
            if let Some(seat) = self.seat(id) {
                seat.outbox.ball(hit.owner, truth);
            }
            return;
        }
        let number = owner.ball.number.wrapping_add(1);
        owner.ball = Report { tick, number, strokes: owner.ball.strokes, ball: *ball };
        owner.hit_by = Some(id);
        let report = owner.ball;
        self.audience().for_each(|s| s.outbox.ball(hit.owner, report));
    }

    fn finish(&mut self, id: u8, f: Finish, now: u32, config: &Config) -> Result<(), Refusal> {
        let mode = self.setup.mode;
        let (longest, last_call) = self.time_limits(config);
        let Phase::Playing { number, start, deadline } = self.phase else { return Ok(()) };
        // There every hole is told by itself, and a highway without an end has no finish.
        if self.is_putt() || self.setup.is_cut_up() || self.setup.is_getaway() || self.setup.is_meet() {
            return Ok(());
        }
        let traffic = self.traffic.as_ref();
        let playing = |s: &&mut Seat| s.id == id && s.playing && s.result.is_none();
        let Some(seat) = self.seats.iter_mut().find(playing) else {
            return Ok(());
        };
        let finished_at = GO_TICK.saturating_add(f.ticks);
        if deadline.is_some_and(|d| finished_at > d) || !seat.lives.may_play(finished_at) {
            return Ok(());
        }
        // The last position we saw must be close enough to the end.
        let road = sim::Road::from_index(self.setup.road);
        let reach = |s: i32, tick: u32, speed: i64| {
            let steps = finished_at.saturating_sub(tick) as i64;
            speed * steps / TICK_RATE as i64 + 20_00 >= least_way(road, s)
        };
        // They may have got into something since.
        let fastest = if seat.sits() { seat.top_speed() } else { MAX_CAR_SPEED };
        // Someone else may have hit the ball in, or hit it just as it dropped.
        let (ball, helped) = (seat.ball, seat.ball.number > 0);
        let scored = match mode {
            Mode::Race | Mode::Getaway => {
                f.strokes == 0
                    && f.style_strokes == 0
                    && reach(seat.starts_from(road) as i32, seat.last.tick, fastest)
            }
            Mode::Golf => {
                f.strokes >= ball.strokes.max(u16::from(!helped))
                    && f.style_strokes as u32 <= sim::MAX_STYLE_STROKES
                    && (helped || reach(ball.ball.s, ball.tick, MAX_BALL_SPEED))
            }
        };
        let on_time = finished_at <= now.saturating_add(EARLY_TICKS)
            && finished_at.saturating_add(EARLY_TICKS) >= seat.last.tick
            && f.ticks >= config.fastest.as_secs() as u32 * TICK_RATE;
        if !scored || !on_time {
            return Err(Refusal::Kicked);
        }
        // Not without the time to drive there, and not with a ball that was never hit.
        let ball_got_there = reach(ball.ball.s, seat.ball_since(finished_at), MAX_BALL_SPEED);
        let got_there = match mode {
            Mode::Golf => helped || !ball.ball.teed || ball_got_there,
            _ => {
                // On foot they only get into what we have already let them have.
                let fastest = match seat.last.body {
                    Body::OnFoot(foot) => {
                        let car = traffic.and_then(|t| t.kind(seat.wants.filter(|v| t.keeper(*v) == Some(seat.slot))?));
                        car.map_or(0, |c| seat.speed_in(c)).max(foot.pace()).max(MAX_FOOT_SPEED)
                    }
                    _ => fastest,
                };
                reach(seat.starts_from(road) as i32, seat.last.tick.max(GO_TICK), fastest)
            }
        };
        if !got_there {
            return Ok(());
        }
        // The boards only take what we saw most of.
        seat.counts = (mode != Mode::Golf || ball_got_there) && seat.seen.saturating_mul(3) >= f.ticks;
        // Only in a car we let them take from the road, and only while it still drives. That is what they say about it:
        // we may have missed a repair, which they never hear once they sit in it, and there is nothing to gain by lying.
        let prize = traffic.and_then(|t| t.prize(seat.ride));
        let bot = seat.bot.is_some();
        let won = prize.filter(|_| !bot && seat.sits() && !seat.claimed.0.is_stuck()).map(CarKind::index);
        seat.result = Some(Score { finish: f, holed: true, won, points: 0 });
        // Bots let people play to the end.
        if deadline.is_none() && !bot {
            let end = finished_at.saturating_add(last_call);
            // An evening has to go on.
            let deadline = Some(if self.tonight.is_some() { end.min(GO_TICK + longest) } else { end });
            self.phase = Phase::Playing { number, start, deadline };
        }
        self.end_if_done();
        Ok(())
    }

    /// Everyone who played has a result. They get the scorecard and look at it for as long as
    /// they like, while the lobby goes on.
    fn end_if_done(&mut self) {
        let playing = matches!(self.phase, Phase::Playing { .. });
        if playing && self.setup.is_meet() {
            if !self.seats.iter().any(|s| s.playing) {
                self.lobby();
            }
            return;
        }
        if playing && self.seats.iter().all(|s| !s.playing || s.result.is_some()) {
            self.ranked = self.ranking();
            if self.tonight.is_some() {
                return self.event_over();
            }
            self.phase = Phase::Results;
            self.keep_results();
            self.count_win();
            // Whoever watched wants to know as well.
            self.show_card(|s| s.playing || s.watching);
            self.lobby();
        }
    }

    /// The scorecard for those who had anything to do with it.
    fn show_card(&mut self, whose: impl Fn(&Seat) -> bool) {
        let card = self.view();
        for seat in self.seats.iter_mut().filter(|s| whose(s) && s.bot.is_none() && !s.gone) {
            seat.reading = true;
            if seat.lost.is_none() {
                seat.outbox.results(card.clone());
            }
        }
        self.card = Some(card);
    }

    /// One more for whoever came first, also if they have left since. Nobody wins alone.
    fn count_win(&mut self) {
        let (mode, road) = (self.setup.mode, sim::Road::from_index(self.setup.road));
        if self.seats.iter().filter(|s| s.playing).count() < 2 {
            return;
        }
        let scores = self.seats.iter().filter(|s| s.playing).filter_map(|s| s.result.filter(|r| r.holed));
        let Some(best) = scores.min_by(|a, b| a.order(b, mode, road)) else { return };
        self.count_wins(|s| s.playing && s.result.is_some_and(|r| r.holed && r.order(&best, mode, road).is_eq()));
    }

    fn count_wins(&mut self, first: impl Fn(&Seat) -> bool) {
        let mut left = Vec::new();
        for seat in self.seats.iter_mut().filter(|s| first(s)) {
            seat.wins = seat.wins.saturating_add(1);
            left.extend(seat.friend.filter(|_| seat.gone));
        }
        for who in left {
            let back = self.seats.iter_mut().find(|s| !s.gone && s.friend == Some(who)).map(|s| &mut s.wins);
            match back.or(self.wins.iter_mut().find(|w| w.0 == who).map(|w| &mut w.1)) {
                Some(wins) => *wins = wins.saturating_add(1),
                None => self.keep_wins(who, 1),
            }
        }
    }

    /// Leaves the results of a match for the leaderboards: of those who finished, drove
    /// themselves where we could see it, and have proven who they are.
    fn keep_results(&self) {
        let Some(tray) = &self.tray else { return };
        let played = |bot: bool| self.seats.iter().filter(|s| s.playing && s.bot.is_some() == bot).count();
        if played(true) > 0 && played(false) < 2 {
            // Winning against the computer alone is no match.
            return;
        }
        let s = &self.setup;
        if s.evening != protocol::Evening::None || s.silly.is_some() {
            return;
        }
        // The putting course has no board yet, and neither has the endless highway.
        if usize::from(s.density) >= sim::SPACINGS.len() || s.is_putt() || s.is_cut_up() || s.is_getaway() || s.is_downhill() {
            return;
        }
        let weather = s.sky();
        for seat in self.seats.iter().filter(|s| s.playing && s.counts) {
            let (Some(Score { finish, holed: true, .. }), Some((player, card))) = (seat.result, &seat.who) else { continue };
            // Nobody but their own game saw the style.
            let claim = sim::Outcome { ticks: finish.ticks, strokes: finish.strokes, style_strokes: 0 };
            // Somebody else's car may have hit their ball on.
            let shared = s.mode == Mode::Golf && seat.ball.number > 0;
            let others = self.seats.iter().filter(|o| shared && o.playing).flat_map(|o| &o.drove);
            // All that they were really in, so none has to be guessed.
            let cars = seat.drove.iter().chain(others).copied();
            let setup = sim::Setup {
                road: sim::Road::from_index(s.road),
                mode: s.mode.into(),
                density: s.density,
                car: seat.car,
                harm: Harm::from_index(s.damage),
                weather,
                tires: seat.tires,
                seed: s.seed,
            };
            if finish.helped || seat.tires != sim::Tires::Street || card.shown == Shown::Off || !is_possible(setup, &claim, cars, false) {
                continue;
            }
            let board = protocol::Board {
                solo: false,
                rules: sim::rules_of(seat.car),
                road: s.road,
                mode: s.mode,
                density: s.density,
                damage: s.damage,
                weather: weather.index(),
            };
            tray.put(Played { player: *player, card: card.clone(), board, car: seat.car.index(), claim });
        }
    }

    /// Ends the match when time is up. Returns whether anything changed.
    fn check_time(&mut self, now: u64, config: &Config) -> bool {
        let Phase::Playing { start, .. } = self.phase else { return false };
        let tick = tick_at(start, now);
        // Whoever only watches the end of a match is not away right after it.
        // Neither is whoever came in the middle of it and waits for the next one.
        self.seats.iter_mut().filter(|s| s.playing || s.lost.is_none() && !s.away).for_each(|s| s.touched = now);
        if self.setup.is_meet() {
            // It goes on for as long as anybody likes. A game that was left open keeps no seat, though.
            let asleep: Vec<u8> = self.seats.iter().filter(|s| now.saturating_sub(s.stirred) >= micros(config.idle)).map(|s| s.id).collect();
            for &id in &asleep {
                if let Some(seat) = self.seat(id) {
                    seat.outbox.close(Refusal::Idle);
                }
                self.leave(id, now);
            }
            return !asleep.is_empty();
        }
        // Out, and nothing more to see.
        let mut over = false;
        for seat in self.seats.iter_mut().filter(|s| s.playing && s.result.is_none() && s.lives.is_over(tick)) {
            seat.give_up(tick);
            over = true;
        }
        if over {
            self.end_if_done();
            return true;
        }
        if self.is_putt() {
            // The holes have limits of their own.
            return self.keep_round(tick);
        }
        if self.robbery.is_some() {
            return self.keep_chasing(tick, now);
        }
        let hurried = self.hurry(tick);
        let Phase::Playing { deadline, .. } = self.phase else { return true };
        let longest = GO_TICK + self.time_limits(config).0;
        let end = deadline.unwrap_or(longest);
        if tick < end.saturating_add(GRACE_TICKS) {
            return hurried;
        }
        for seat in self.seats.iter_mut().filter(|s| s.playing) {
            seat.give_up(end);
        }
        self.end_if_done();
        true
    }

    /// Everyone who isn't a bot. Those who left during a match are only on its card.
    fn people(&self) -> usize {
        self.seats.iter().filter(|s| s.bot.is_none() && !s.gone).count()
    }

    fn bots_here(&self) -> usize {
        self.seats.iter().filter(|s| s.bot.is_some()).count()
    }

    /// Between matches: as many bots as the lobby wants, but only with people around,
    /// and never in a seat that one of them needs. Returns whether anything changed.
    fn staff(&mut self, agency: &mut Agency) -> bool {
        if self.phase != Phase::Lobby {
            return false;
        }
        let Bots { count, skill } = self.bots;
        // They only know how to race.
        let wanted = if self.people() == 0 || self.setup.is_meet() { 0 } else { (count as usize).min((self.places() as usize).saturating_sub(self.people())) };
        let before = self.seats.len();
        let mut kept = 0;
        self.seats.retain(|s| {
            kept += usize::from(s.bot == Some(skill));
            s.bot.is_none() || s.bot == Some(skill) && kept <= wanted
        });
        let mut changed = self.seats.len() != before;
        while self.bots_here() < wanted {
            let spare = if self.preset.is_some() { agency.spare } else { agency.spare.min(agency.spare_for_players) };
            let Some(crew) = agency.crew.filter(|_| spare > 0) else { break };
            agency.spare -= 1;
            if self.preset.is_none() {
                agency.spare_for_players -= 1;
            }
            *agency.connections += 1;
            let connection = *agency.connections;
            // Somebody else every time, and nobody twice.
            let here = |who: usize| self.seats.iter().any(|s| s.bot.is_some() && s.name == bots::CAST[who].name);
            let first = random::<1>()[0] as usize;
            let who = (first..).map(|i| i % bots::CAST.len()).find(|&i| !here(i)).expect("more of them than seats");
            let actor = &bots::CAST[who];
            let outbox = Arc::new(Outbox::default());
            let id = self.sit(actor.name, actor.car, actor.look(), outbox.clone(), connection);
            self.seat(id).expect("just seated").bot = Some(skill);
            let key = Key { code: self.code.clone(), player: id, connection };
            if crew.send(Hired { key, outbox, who, skill }).is_err() {
                self.seats.pop();
                break;
            }
            changed = true;
        }
        changed
    }

    /// A bot gives its seat to somebody who comes in, also during a match if it has to:
    /// first one that isn't driving, then whoever is last. Returns what it had in Party Night.
    fn make_room(&mut self) -> [u8; protocol::EVENTS] {
        if self.seats.iter().filter(|s| !s.gone).count() < self.places() as usize {
            return Default::default();
        }
        let road = sim::Road::from_index(self.setup.road);
        let bots = self.seats.iter().enumerate().filter(|(_, s)| s.bot.is_some() && !s.gone);
        let least = bots.min_by_key(|(_, s)| (s.playing, s.result.is_none(), progress(road, s.position()))).map(|(i, _)| i);
        if let Some(at) = least {
            let points = self.seats.remove(at).points;
            self.end_if_done();
            return points;
        }
        Default::default()
    }

    /// Whoever comes late to Party Night goes on with the points of the bot that made room.
    fn takes_over(&mut self, id: u8, points: [u8; protocol::EVENTS]) {
        if let Some(seat) = self.seat(id) {
            seat.points = points;
        }
    }

    /// People who are done don't wait for bots for long, and not at all if they all say so. Nobody waits for bots
    /// that have nobody left to race. Returns whether the end has moved.
    fn hurry(&mut self, tick: u32) -> bool {
        let Phase::Playing { number, start, deadline } = self.phase else { return false };
        if self.bots_here() == 0 || self.seats.iter().any(|s| s.playing && s.bot.is_none() && s.result.is_none()) {
            return false;
        }
        let people = || self.seats.iter().filter(|s| s.playing && s.bot.is_none() && !s.gone);
        let eager = people().any(|s| s.round.card.eager) && people().all(|s| s.round.card.eager || s.lost.is_some());
        let last = if people().next().is_some() && !eager { tick + BOTS_WAIT[usize::from(self.setup.mode == Mode::Golf)] } else { tick.saturating_sub(GRACE_TICKS) };
        if deadline.is_some_and(|d| d <= last) {
            return false;
        }
        self.phase = Phase::Playing { number, start, deadline: Some(last) };
        true
    }
}

/// Whether one of them has blocked the other. Then neither hears or reads the other.
fn apart(a: &Seat, b: &Seat) -> bool {
    a.shunned.contains(&b.id) || b.shunned.contains(&a.id)
}

impl Seat {
    fn has_blocked(&self, who: &Who) -> bool {
        !self.shuns.is_empty() && self.shuns.contains(&shade(&self.token, Code(*who)))
    }

    fn is_ready(&self) -> bool {
        self.ready || self.bot.is_some()
    }

    fn is_there(&self) -> bool {
        !self.gone && self.lost.is_none() && !self.away
    }

    /// Whether they have asked for a lot in a short time.
    fn asks_too_much(&mut self, now: u64) -> bool {
        let next = self.asked.max(now) + ASK_EVERY;
        let over = next > now + ASK_BURST * ASK_EVERY;
        if !over {
            self.asked = next;
        }
        over
    }

    /// Along the road, in cm.
    fn position(&self) -> i64 {
        self.last.position() as i64
    }

    fn sits(&self) -> bool {
        matches!(self.last.body, Body::Driving(_))
    }

    /// The vehicle that somebody else drives them in.
    fn rides(&self) -> Option<u16> {
        if let Body::OnFoot(foot) = self.last.body { foot.rides() } else { None }
    }

    /// Whether they were in a car at this step.
    fn sat(&self, tick: u32) -> bool {
        self.sits() || !self.lives.is_alive() && tick <= self.fell
    }

    /// As far as they have really got: ghosts always come back before the finish.
    fn starts_from(&self, road: sim::Road) -> i64 {
        let most = (COURSE_LENGTH - sim::SHORT_OF_FINISH) as i64 * 100;
        if self.lives.is_alive() || progress(road, self.position()) <= most { self.position() } else { most }
    }

    /// The car where they last had it, but not moving.
    fn stopped(&self, road: sim::Road) -> Option<sim::Body> {
        Some(sim::Body { vx: 0.0, vs: 0.0, spin: 0.0, ..self.body(road, self.last.tick)? })
    }

    /// Whether they can be back on the road like this, after being a ghost.
    fn comes_back(&self, new: &State, now: u32, road: sim::Road) -> bool {
        let (x, s, pace) = match new.body {
            Body::Driving(car) => (car.x, car.s, (car.speed as i64).abs()),
            Body::OnFoot(foot) => (foot.x, foot.s, foot.pace()),
            _ => return false,
        };
        let steps = driven_for(self.last.tick, new.tick);
        let since = |tick: u32| steps.min(new.tick.saturating_sub(tick).into());
        // If they have died since we last heard from them, they also drove before that.
        let up = self.lives.back_at().unwrap_or(0).max(self.last.tick).max(GO_TICK);
        let alive = since(up);
        let driven = if new.deaths > self.lives.deaths { since(up.saturating_add(sim::SKIP_AFTER + sim::HAUNT)) } else { alive };
        // On the short way of the dirt track it counts for more than the meters that it is.
        let counts = if road == sim::Road::DivotDowns { 3 } else { 2 };
        let along = |speed: i64, steps: i64| gained(speed, &self.last, new, road) * steps / TICK_RATE as i64 * counts / 2;
        // Where the ghost can have got to until then, and from there in the car.
        let ridden = match self.last.body {
            Body::Ghost(g) if g.on.is_none() => along(if self.strayed { STRAYS } else { 11_00 }, steps - alive),
            _ => along(MAX_CAR_SPEED, steps - alive),
        };
        let most = (COURSE_LENGTH - sim::SHORT_OF_FINISH) as i64 * 100;
        let from = (progress(road, self.position()) + ridden + along(MAX_CAR_SPEED, alive - driven) + 12_00).min(most + 1_00);
        new.tick > self.last.tick
            && new.tick <= now.saturating_add(EARLY_TICKS)
            && on_course(road, x, s)
            && (-265_00..=from + along(MAX_CAR_SPEED, driven)).contains(&progress(road, s as i64))
            && on_road(road, s)
            // From a standstill.
            && pace <= 5_00 + 30_00 * driven / TICK_RATE as i64
    }

    /// Nothing mends itself. Whoever says so is still believed to have what we know of,
    /// and each time they say something new it counts as cheating.
    fn own_up(&mut self, state: &mut State, known: sim::Damage) {
        let said = std::mem::replace(&mut self.claimed, state.damage);
        if !state.damage.0.covers(&known) && state.damage != said {
            self.strikes += 1;
        }
        state.damage.0 = state.damage.0.worse_of(&known);
    }

    /// On foot, parts of their last car can be mended one at a time: standing beside
    /// them, after long enough at work. Returns what everyone has to hear about it.
    fn repair(&mut self, traffic: &mut Traffic, state: &mut State, foot: protocol::Foot, believed: bool) -> Option<crate::traffic::News> {
        let Body::OnFoot(before) = self.last.body else { return None };
        let steps = state.tick.saturating_sub(self.last.tick);
        let beside = |part: Part| {
            [before, foot].iter().any(|f| {
                traffic.beyond_reach(self.ride, part, &f.walker()).is_some_and(|far| far < ARM)
            })
        };
        // Updates get lost, so the time in between counts if it can.
        self.work += match (before.act, foot.act) {
            _ if !Part::ALL.into_iter().any(beside) || traffic.is_overturned(self.ride) => 0,
            (Act::Fixing, _) => steps.min(2 * TICK_RATE),
            (_, Act::Fixing) => steps.min(TICK_RATE / 4),
            _ => 0,
        };
        self.work = self.work.min((sim::LONGEST_FIX * 1.5) as u32 * TICK_RATE);
        let said = std::mem::replace(&mut self.claimed, state.damage);
        // What they have said all along may be from before somebody else drove it.
        let believed = believed && state.damage != said;
        let known = traffic.damage(self.ride).unwrap_or(self.last.damage.0);
        let free = traffic.keeper(self.ride).is_none();
        let (mut now, mut honest) = (known, true);
        for part in Part::ALL.into_iter().filter(|p| state.damage.0.level(*p) < known.level(*p)) {
            let needed = (part.fix_seconds(known.level(part)) * 0.93 * TICK_RATE as f32) as u32;
            if state.damage.0.level(part) == 0 && (believed || beside(part) && free && self.work >= needed) {
                self.work = self.work.saturating_sub(needed);
                now.set(part, 0);
            } else {
                honest = false;
            }
        }
        let news = !honest && state.damage != said;
        self.strikes += u32::from(news);
        state.damage.0 = now;
        // Those who are wrong about it hear how it really is.
        if now != known || news { traffic.mend(self.ride, now) } else { None }
    }

    /// Whether the game could have got them from their last position to this one.
    /// `hole`: there is one at the end, which cars are put back from. `pushed`: see `Party::pushed_along`.
    fn believes(&mut self, new: &State, now: u32, road: sim::Road, hole: bool, pushed: i64) -> bool {
        let mut rides = false;
        let to = match new.body {
            Body::OnFoot(foot) => {
                rides = foot.rides().is_some() || self.rides().is_some();
                Some(foot)
            }
            Body::Dying(foot, _) => Some(foot),
            Body::Ghost(ghost) => {
                rides = ghost.on.is_some() || matches!(self.last.body, Body::Ghost(g) if g.on.is_some());
                Some(ghost.foot)
            }
            Body::Driving(_) => None,
        };
        let Some(to) = to else {
            // What they get into may be faster than what they had.
            let top = if self.sits() { self.top_speed() } else { MAX_CAR_SPEED };
            let Some(lead) = plausible(&self.last, new, now, top, road, hole, self.lead) else { return false };
            self.lead = lead;
            return true;
        };
        let before = match self.last.body {
            Body::Driving(car) => (car.speed as i64).abs(),
            Body::OnFoot(foot) | Body::Dying(foot, _) => foot.pace(),
            Body::Ghost(ghost) => ghost.foot.pace(),
        };
        // Only a ghost gets off something that we have elsewhere. Anybody could say that they were one.
        let strays = if self.strayed && matches!(new.body, Body::Ghost(_)) { STRAYS } else { 0 };
        let limit = if rides { MAX_CAR_SPEED } else { to.limit(before).max(pushed).max(strays) };
        let steps = driven_for(self.last.tick, new.tick);
        // Out of the car after a hole of mini golf they are beside the cup at once.
        let aside = self.is_watching() && self.sits();
        let moved = if aside { 0 } else { between(road, to.s.into(), self.position()) };
        // Small steps too far add up, so running faster than possible doesn't work.
        let limit_along = gained(limit.max(before), &self.last, new, road);
        // A car that can't go on is left as soon as it is back from the hole, before anybody hears of it there.
        let put_back = hole && self.sits() && put_back(&self.last, new, hole, limit_along * steps / TICK_RATE as i64);
        let lead = if put_back { 0 } else { (self.lead + moved - limit_along * steps / TICK_RATE as i64).max(0) };
        let fine = new.tick > self.last.tick
            && new.tick <= now.saturating_add(EARLY_TICKS)
            && new.tick >= GO_TICK
            && on_course(road, to.x, to.s)
            && (lowest(road, -3_00)..=30_00).contains(&to.y)
            && on_road(road, to.s)
            && to.pace() <= limit
            && lead <= 12_00;
        if fine {
            self.lead = lead;
        }
        fine
    }

    fn top_speed(&self) -> i64 {
        if !self.sits() {
            return MAX_FOOT_SPEED;
        }
        self.car_speed()
    }

    fn car_speed(&self) -> i64 {
        self.speed_in(self.driving)
    }

    fn speed_in(&self, car: CarKind) -> i64 {
        // A hill pulls at everything alike.
        let most = if self.downhill { sim::downhill::FASTEST } else { car.spec().boost_top_speed };
        (most * 100.0) as i64 + SPARE_SPEED
    }

    /// Whether their car could have touched something there, at `tick`: going by where it was just before and after that.
    fn near(&self, road: sim::Road, s: i32, tick: u32) -> bool {
        let known = || self.trail.iter().copied().chain([(self.last.tick, self.last.position())]);
        let before = known().filter(|k| k.0 <= tick).max_by_key(|k| k.0);
        let after = known().filter(|k| k.0 > tick).min_by_key(|k| k.0);
        if after.is_none() && before.is_none_or(|k| tick > k.0 + TICK_RATE / 4) {
            return false;
        }
        before.into_iter().chain(after).any(|(at, place)| {
            let steps = driven_for(at.min(tick), at.max(tick));
            // Up to half a bus and half a truck between their middles.
            between(road, s.into(), place.into()) <= self.car_speed() * steps / TICK_RATE as i64 + 25_00
        })
    }

    /// Remembers where they are, for news that comes late.
    fn leaves_trail(&mut self, state: &State) {
        if self.trail.back().is_none_or(|k| state.tick >= k.0 + TICK_RATE / 20) {
            self.trail.push_back((state.tick, state.position()));
        }
        // One of them may be older, as there can be a gap after it.
        while self.trail.get(1).is_some_and(|k| k.0.saturating_add(TOO_LATE) < state.tick) {
            self.trail.pop_front();
        }
    }

    /// Since when their ball can have gone somewhere that we don't know of, by `tick`. A game says so at once if its
    /// ball moves, so while we hear where they are and nothing about the ball, it lies still. News of a hit by somebody
    /// else may be late, though.
    fn ball_since(&self, tick: u32) -> u32 {
        self.ball.tick.max(self.last.tick.min(tick).saturating_sub(TOO_LATE)).max(GO_TICK)
    }

    /// Whether to take in a shove at all: one of each vehicle for each step, and no more than we have the time to
    /// work out. Counts what it takes.
    fn may_shove(&mut self, shove: &protocol::Shove, tick: u32, now: u64) -> bool {
        let ago = tick.saturating_sub(shove.tick);
        let known = self.shoved.iter().any(|s| s.0 == shove.vehicle && s.1 >= shove.tick);
        let next = self.replayed.max(now) + (u64::from(ago) + 1) * REPLAY_STEP;
        let may = ago <= TOO_LATE && !known && next <= now + REPLAY_BURST;
        if may {
            self.replayed = next;
        }
        may
    }

    /// Remembers one that counted, for as long as another one could come from before it.
    fn note_shove(&mut self, shove: &protocol::Shove, tick: u32) {
        self.shoved.retain(|s| s.0 != shove.vehicle && s.1.saturating_add(TOO_LATE) >= tick);
        self.shoved.push((shove.vehicle, shove.tick));
    }

    /// Counts something impossible. An error means it was once too often.
    fn strike(&mut self) -> Result<(), Refusal> {
        self.strikes += 1;
        if self.strikes > MAX_STRIKES { Err(Refusal::Kicked) } else { Ok(()) }
    }

    /// The car as traffic sees it at a step of the match.
    fn obstacle(&self, road: sim::Road, tick: u32) -> Option<sim::Body> {
        let late = tick.saturating_sub(self.last.tick);
        if !self.playing || self.gone || self.result.is_some() || self.run.is_cleared(tick) || self.is_watching() || matches!(self.last.body, Body::Ghost(_)) || self.rides().is_some() || (late > SILENT && tick > GO_TICK + SILENT) {
            return None;
        }
        self.body(road, tick)
    }

    /// Their car, or they themselves, at a step not long after the last we heard.
    fn body(&self, road: sim::Road, tick: u32) -> Option<sim::Body> {
        let late = tick.saturating_sub(self.last.tick) as f32 * sim::DT;
        let car = match self.last.body {
            Body::Driving(car) => car,
            Body::OnFoot(foot) | Body::Dying(foot, _) => return Some(foot.ahead(road, late).body()),
            Body::Ghost(ghost) => return Some(ghost.foot.ahead(road, late).body()),
        };
        let p = car.ahead(road, late);
        let mut car = sim::Car::new(self.driving);
        (car.x, car.s, car.speed, car.yaw) = (p.x, p.s, p.speed, p.yaw);
        car.drift = sim::wrap(p.heading - p.yaw);
        Some(car.body())
    }

    /// How high their car is, how fast it goes up and how it is tilted, if it isn't just standing there.
    fn tumbles(&self, road: sim::Road, tick: u32) -> Option<(f32, f32, sim::Tilt)> {
        let Body::Driving(car) = self.last.body else { return None };
        let p = car.ahead(road, tick.saturating_sub(self.last.tick) as f32 * sim::DT);
        let t = car.tilt.filter(|_| road.tumbles() && !self.driving.is_bike())?;
        Some((p.y, f32::from(t.rise) / 100.0, sim::Tilt { roll: p.lean, pitch: p.pitch, ..t.tilt() })).filter(can_be)
    }

    /// How high their bike is, how fast it goes up and how far it leans.
    fn leans(&self, road: sim::Road, tick: u32) -> Option<(f32, f32, f32)> {
        let Body::Driving(car) = self.last.body else { return None };
        let late = tick.saturating_sub(self.last.tick) as f32 * sim::DT;
        let p = car.ahead(road, late);
        let rise = car.tilt.filter(|_| p.flies).map_or(0.0, |t| f32::from(t.rise) / 100.0 - sim::GRAVITY * late);
        let sane = (p.y - road.floor(p.x, p.s)).abs() < 40.0 && rise.abs() < 30.0;
        (self.driving.is_bike() && sane).then_some((p.y, rise, p.lean))
    }

    /// The same for one that they were thrown out of, as they tell it.
    fn flies(&self, air: protocol::Air) -> Option<(f32, f32, sim::Tilt)> {
        let v = |v: i16| f32::from(v);
        let tilt = sim::Tilt { roll: v(air.roll) / 1000.0, rolling: v(air.roll_speed) / 1000.0, ..Default::default() };
        Some((v(air.y) / 100.0, v(air.rise) / 100.0, tilt)).filter(|f| !self.driving.is_bike() && can_be(f))
    }

    /// Somebody on foot who repairs or heaves something, as far as we know.
    fn busy(&self) -> Option<sim::Walker> {
        let Body::OnFoot(foot) = self.last.body else { return None };
        Some(foot.walker()).filter(|w| w.fixing)
    }

    /// Out of time, or left: scored on what they had, but not holed. In Cut Up that is how it always ends.
    fn give_up(&mut self, tick: u32) {
        let ticks = tick.saturating_sub(GO_TICK);
        let finish = Finish { ticks, strokes: self.ball.strokes, style_strokes: 0, helped: false };
        self.result.get_or_insert(Score { finish, holed: !self.gone && self.run.best() + self.loot > 0, won: None, points: self.run.best() + self.loot });
    }
}

/// Where somebody is and which way they face, in a car or out of it.
fn stands(body: &Body) -> (bool, i16, i32, i16) {
    match body {
        Body::Driving(car) => (true, car.x, car.s, car.yaw),
        Body::OnFoot(foot) | Body::Dying(foot, _) => (false, foot.x, foot.s, foot.yaw),
        Body::Ghost(ghost) => (false, ghost.foot.x, ghost.foot.s, ghost.foot.yaw),
    }
}

/// Whether a car can fly like that at all.
fn can_be(&(y, rise, tilt): &(f32, f32, sim::Tilt)) -> bool {
    (-0.1..30.0).contains(&y) && rise.abs() < 30.0 && tilt.rolling.abs() < 32.0
}

/// How far apart two places along the road are, in cm. On the dirt track one of them may be on the short way, which has numbers
/// of its own, and the other on the oval beside it.
fn between(road: sim::Road, a: i64, b: i64) -> i64 {
    if road == sim::Road::DivotDowns { (road.between(a as f32 / 100.0, b as f32 / 100.0) * 100.0) as i64 } else { (a - b).abs() }
}

/// How far somebody there has come, in cm: see `sim::Road::progress`.
fn progress(road: sim::Road, s: i64) -> i64 {
    if road == sim::Road::DivotDowns { (road.progress(s as f32 / 100.0) * 100.0) as i64 } else { s }
}

/// Whether the road gets that far.
fn on_road(road: sim::Road, s: i32) -> bool {
    ROAD.contains(&s) || road == sim::Road::DivotDowns && road.has(s as f32 / 100.0)
}

/// Between the barriers, wherever they are on this course.
fn on_course(road: sim::Road, x: i16, s: i32) -> bool {
    let (x, s) = (x as f32 / 100.0, s as f32 / 100.0);
    // Both are rounded, and the barriers may run at an angle.
    (x - road.keep_in(x, s, 0.0)).abs() < 0.03
}

/// Steps in which something can have moved. Nothing does before the start.
fn driven_for(last: u32, tick: u32) -> i64 {
    tick.saturating_sub(last.max(GO_TICK)).into()
}

/// How far along the road a ball can have flown in so many steps, in cm. High over the inside of a bend it gets along
/// faster than it flies.
fn flown(from: &protocol::Ball, to: &protocol::Ball, steps: i64, road: sim::Road) -> i64 {
    let gain = |b: &protocol::Ball| road.gain(f32::from(b.x) / 100.0, b.s as f32 / 100.0);
    (MAX_BALL_SPEED as f32 * gain(from).max(gain(to)).max(1.0)) as i64 * steps / TICK_RATE as i64
}

/// The shortest way there can be from here to the end, on the inside of every bend, in cm.
fn least_way(road: sim::Road, from: i32) -> i64 {
    const PIECE: f32 = 10.0;
    if road == sim::Road::DivotDowns {
        return (sim::dirt::least_way(from as f32 / 100.0) * 100.0) as i64;
    }
    let mut s = from as f32 / 100.0;
    let mut way = 0.0;
    while s < COURSE_LENGTH {
        let gain = |side: f32| road.gain(road.keep_in(side * 1000.0, s, 0.0), s);
        way += PIECE.min(COURSE_LENGTH - s) / gain(-1.0).max(gain(1.0)).max(1.0);
        s += PIECE;
    }
    (way * 100.0) as i64
}

/// How far along the road this speed gets anyone: further than they move on the inside
/// of a bend.
fn gained(speed: i64, last: &State, new: &State, road: sim::Road) -> i64 {
    let gain = |state: &State| {
        let x = match state.body {
            Body::Driving(car) => car.x,
            Body::OnFoot(foot) | Body::Dying(foot, _) => foot.x,
            Body::Ghost(ghost) => ghost.foot.x,
        };
        road.gain(x as f32 / 100.0, state.position() as f32 / 100.0)
    };
    (speed as f32 * gain(last).max(gain(new)).max(1.0)) as i64
}

/// How deep something can be, in cm. The putting course has cups, pits and holes that lead downhill.
fn lowest(road: sim::Road, usual: i16) -> i16 {
    if road == sim::Road::PuttPalace { -12_00 } else { usual }
}

fn ball_in_bounds(b: &protocol::Ball, road: sim::Road) -> bool {
    on_course(road, b.x, b.s)
        // No limit upwards: a good hit on a ramp gets one higher than anybody would guess.
        && b.y >= lowest(road, 0)
        && (-195_00..=3035_00).contains(&b.s)
        && b.curl.unsigned_abs() <= 10_00
        && [b.vx, b.vy, b.vs].iter().all(|v| (*v as i64).abs() <= MAX_BALL_SPEED)
}

/// Out of the hole, and back a little to go round it. `driven`: how far they can have got since, in cm.
fn put_back(last: &State, new: &State, hole: bool, driven: i64) -> bool {
    let from_end = |s: i64| (s - COURSE_LENGTH as i64 * 100).abs();
    let (before, after) = (from_end(last.position() as i64), from_end(new.position() as i64));
    let pulled_out = before <= 4_00 && after <= 50_00;
    // After a crash close to it as well: see `World::respawn`. The wreck may have slid a little.
    let crashed = |body: &Body| matches!(body, Body::Driving(c) if c.flags & CRASHED != 0);
    let again = hole && crashed(&last.body) && !crashed(&new.body) && before <= 47_00 && (after - 45_00).abs() <= 2_00 + driven;
    pulled_out || again
}

/// Whether the game could have got from one position to the other, and if so how much further
/// it is by now than it can have driven, in cm. Small steps too far add up, or somebody who says
/// where they are often enough would be as fast as they like.
fn plausible(last: &State, new: &State, now: u32, top_speed: i64, road: sim::Road, hole: bool, lead: i64) -> Option<i64> {
    if new.tick <= last.tick || new.tick > now.saturating_add(EARLY_TICKS) {
        return None;
    }
    let steps = driven_for(last.tick, new.tick);
    let Body::Driving(to) = new.body else { return None };
    let moved = between(road, to.s.into(), last.position().into());
    let along = gained(top_speed, last, new, road);
    let driven = along * steps / TICK_RATE as i64;
    let ahead = (lead + moved - driven).max(0);
    // Nobody leaves the grid before the start, not even bit by bit.
    let most = if new.tick < GO_TICK { 50 } else { 12_00 };
    // Down the hill anybody may begin again, and gains nothing by it.
    let start = (sim::GRID * 100.0) as i64;
    let begins_again = road.coasts() && new.tick > GO_TICK && (start - 14_00..=start + 1_00 + driven).contains(&to.s.into());
    let put_back = begins_again || put_back(last, new, hole, driven);
    let fine = on_course(road, to.x, to.s)
        && (to.speed as i64).abs() <= top_speed
        && on_road(road, to.s)
        && (ahead <= most || put_back);
    fine.then_some(if put_back { 0 } else { ahead })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    const SECOND: u64 = 1_000_000;

    fn play(state: State) -> ToServer {
        ToServer::Play(Play { state: Some(state), ..Play::default() })
    }

    fn moved(mut state: State, change: fn(&mut Car)) -> State {
        let Body::Driving(car) = &mut state.body else { panic!("on foot") };
        change(car);
        state
    }

    fn create(name: &str, password: &str) -> Enter {
        Enter::Create { name: name.into(), password: Password(password.into()) }
    }

    fn join(code: &str, password: &str) -> Enter {
        Enter::Join { code: code.into(), password: Password(password.into()) }
    }

    const HOME: IpAddr = IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);

    struct Table {
        rooms: Rooms,
        now: u64,
        seats: Vec<(Key, Arc<Outbox>)>,
        /// Of the server, for whoever enters next.
        password: Password,
        /// Where everybody comes from. Otherwise each has an address of their own.
        from: Option<u8>,
    }

    impl Table {
        /// A room with this many players, who are called P0, P1...
        fn new(players: usize) -> Self {
            let mut t = Self { rooms: Rooms::new(Config::default()), now: SECOND, seats: vec![], password: Password::default(), from: None };
            for i in 0..players {
                let enter = match t.seats.first() {
                    None => create("", ""),
                    Some((key, _)) => join(&key.code.to_lowercase(), ""),
                };
                t.enter(&format!("P{i}"), enter).unwrap();
            }
            t
        }

        fn enter(&mut self, name: &str, enter: Enter) -> Result<usize, Refusal> {
            self.enter_with(name, enter, Outbox::default())
        }

        /// With a game that knows why somebody is banned.
        fn enter_knowing(&mut self, name: &str, enter: Enter) -> Result<usize, Refusal> {
            self.enter_with(name, enter, Outbox::knowing())
        }

        fn enter_with(&mut self, name: &str, enter: Enter, outbox: Outbox) -> Result<usize, Refusal> {
            let outbox = Arc::new(outbox);
            let hello = Hello { name: name.into(), car: 0, look: Look::default(), password: self.password.clone(), enter };
            let from = IpAddr::from([10, 0, 0, self.from.unwrap_or(self.seats.len() as u8)]);
            let key = self.rooms.enter(self.now, from, hello, true, outbox.clone())?;
            self.seats.push((key, outbox));
            Ok(self.seats.len() - 1)
        }

        fn say(&mut self, who: usize, message: ToServer) -> Result<(), Refusal> {
            self.rooms.receive(self.now, &self.seats[who].0, message)
        }

        fn wait(&mut self, seconds: f64) {
            for _ in 0..(seconds * 4.0).ceil() as u32 {
                self.now += SECOND / 4;
                self.rooms.tick(self.now);
            }
        }

        fn room(&self) -> Room {
            self.rooms.rooms[&self.seats[0].0.code].view()
        }

        fn party(&self) -> &Party {
            &self.rooms.rooms[&self.seats[0].0.code]
        }

        /// The scorecard, once the match is over.
        fn over(&self) -> Option<&Room> {
            self.rooms.rooms[&self.seats[0].0.code].card.as_ref()
        }

        fn start(&mut self) {
            for i in 0..self.seats.len() {
                self.say(i, ToServer::Back).unwrap();
                self.say(i, ToServer::Ready(true)).unwrap();
            }
            self.say(0, ToServer::Start).unwrap();
            assert!(matches!(self.room().phase, Phase::Playing { .. }));
        }

        fn setup(&mut self, mode: Mode) {
            self.say(0, ToServer::Setup(Setup { mode, road: 0, seed: 3, density: 2, damage: 1, weather: 0, contact: false, balls: true, carts: true, evening: Default::default(), silly: None, begins: 0, aim_line: true })).unwrap();
        }

        /// Goes to this step of the match.
        fn go(&mut self, tick: u32) {
            let Phase::Playing { start, .. } = self.room().phase else { panic!("over") };
            self.now = start + (u64::from(tick) * SECOND).div_ceil(TICK_RATE.into());
            self.rooms.tick(self.now);
        }

        /// A player is this far down the road, in meters, and their ball there. True if we believe where they are.
        fn tell(&mut self, who: usize, tick: u32, s: f32, ball: Option<f32>) -> bool {
            let Body::Driving(car) = self.last(who).body else { panic!("on foot") };
            let state = State { tick, body: Body::Driving(Car { s: (s * 100.0) as i32, speed: 20_00, ..car }), ..self.last(who) };
            let ball = ball.map(|s| Report { tick, ball: protocol::Ball { y: 80, s: (s * 100.0) as i32, ..Default::default() }, ..self.ball(who) });
            self.say(who, ToServer::Play(Play { state: Some(state), ball, ..Play::default() })).unwrap();
            self.last(who).tick == tick
        }

        /// The vehicle nearest to a place at a step, and where it was then.
        fn vehicle_at(&self, tick: u32, s: f32) -> (u16, protocol::Loose) {
            let Phase::Playing { start, .. } = self.room().phase else { panic!("over") };
            let ago = (tick_at(start, self.now) - tick) as f32 / TICK_RATE as f32;
            let traffic = self.party().traffic.as_ref().unwrap();
            let all = (0u16..).take_while(|v| traffic.kind(*v).is_some()).filter_map(|v| Some((v, traffic.place(v)?)));
            // The last ones are what the players drive.
            let all = all.filter(|v| (0..sim::PLAYERS).all(|slot| traffic.own(slot) != v.0));
            let was = |b: &sim::Body| b.s - b.vs * ago;
            let (vehicle, b) = all.min_by(|a, b| (was(&a.1) - s).abs().total_cmp(&(was(&b.1) - s).abs())).unwrap();
            (vehicle, protocol::Loose { x: (b.x * 100.0) as i16, s: (was(&b) * 100.0) as i32, wrecked: Some(0), ..Default::default() })
        }

        /// Whether a player's shove of a vehicle counts.
        fn shoves(&mut self, who: usize, state: Option<State>, tick: u32, (vehicle, loose): (u16, protocol::Loose)) -> bool {
            let mark = self.seat(who).heard.wrapping_add(1);
            self.say(who, ToServer::Play(Play { state, shoves: vec![protocol::Shove { mark, tick, vehicle, loose }], ..Play::default() })).unwrap();
            self.seat(who).shoved.contains(&(vehicle, tick))
        }

        /// Everybody has proven who they are, and results are kept here.
        fn known(&mut self) -> Arc<Tray> {
            let tray = Arc::new(Tray::default());
            self.rooms.rooms.values_mut().for_each(|p| p.tray = Some(tray.clone()));
            for who in 0..self.seats.len() {
                let (code, token) = (self.seats[0].0.code.clone(), self.seat(who).token);
                assert!(self.rooms.know(&code, &token, Id([who as u8; 32]), NameCard { at: 1, shown: Shown::Name, name: format!("P{who}") }));
            }
            tray
        }

        /// Moves a player down the road at a believable speed, `seconds` long.
        fn drive(&mut self, who: usize, seconds: u32) -> Result<(), Refusal> {
            let race = self.room().setup.mode == Mode::Race;
            for _ in 0..seconds {
                self.now += SECOND;
                self.rooms.tick(self.now);
                let Phase::Playing { start, .. } = self.room().phase else { return Ok(()) };
                let last = self.last(who);
                let tick = tick_at(start, self.now);
                let ds = 60_00 * (tick - last.tick.max(GO_TICK).min(tick)) as i32 / TICK_RATE as i32;
                let Body::Driving(car) = last.body else { panic!("on foot") };
                let s = (car.s + ds).min(2995_00);
                let ball = protocol::Ball { y: 80, s: (s + 50_00).min(2990_00), ..Default::default() };
                let report = Report { tick, ball, ..self.ball(who) };
                let state = State { tick, body: Body::Driving(Car { s, speed: 60_00, ..car }), ..last };
                let ball = (!race && tick > GO_TICK).then_some(report);
                self.say(who, ToServer::Play(Play { state: Some(state), ball, ..Play::default() }))?;
            }
            Ok(())
        }

        fn ball(&self, who: usize) -> Report {
            self.seat(who).ball
        }

        fn seat(&self, who: usize) -> &Seat {
            let key = &self.seats[who].0;
            self.rooms.rooms[&key.code].seats.iter().find(|s| s.id == key.player).unwrap()
        }

        /// Everything about play that is waiting for a player.
        fn news(&self, who: usize) -> Vec<protocol::News> {
            let (mut all, mut now) = (Vec::new(), Instant::now());
            loop {
                match self.seats[who].1.next(now) {
                    crate::outbox::Next::Send(bytes) => {
                        if let Ok(protocol::ToClient::News(n)) = protocol::decode_to_client(&bytes) {
                            self.seats[who].1.confirm(n.number);
                            all.push(n);
                        }
                    }
                    crate::outbox::Next::Wait(Some(time)) => now += time,
                    _ => break,
                }
            }
            all
        }

        fn last(&self, who: usize) -> State {
            self.seat(who).last
        }

        /// Reports a finish `late` seconds after the player's last position.
        fn finish(&mut self, who: usize, strokes: u16) -> Result<(), Refusal> {
            let ticks = self.last(who).tick - GO_TICK + 24;
            self.say(who, ToServer::Finish(Finish { ticks, strokes, style_strokes: 0, helped: false }))
        }

        fn notice(&self, who: usize) -> Option<Notice> {
            let mut found = None;
            while let crate::outbox::Next::Send(bytes) = self.seats[who].1.next(Instant::now()) {
                if let Ok(protocol::ToClient::Notice(n)) = protocol::decode_to_client(&bytes) {
                    found = Some(n);
                }
            }
            found
        }
    }

    #[test]
    fn a_match_only_keeps_results_of_those_who_drove_and_proved_who_they_are() {
        let mut t = Table::new(4);
        let tray = Arc::new(Tray::default());
        t.rooms.rooms.values_mut().for_each(|p| p.tray = Some(tray.clone()));
        t.setup(Mode::Race);
        for who in 0..3 {
            let (code, token) = (t.seats[0].0.code.clone(), t.seat(who).token);
            let shown = if who == 2 { Shown::Off } else { Shown::Name };
            let card = NameCard { at: 1, shown, name: format!("P{who}") };
            assert!(t.rooms.know(&code, &token, Id([who as u8; 32]), card.clone()));
            assert!(!t.rooms.know(&code, &[7; 16], Id([9; 32]), card));
        }
        t.start();
        t.drive(0, 68).unwrap();
        for who in 1..4 {
            let there = State { ride: t.last(who).ride, ..t.last(0) };
            t.say(who, play(moved(State { tick: GO_TICK + 1000, ..there }, |c| c.s = 100_00))).unwrap();
            t.say(who, play(there)).unwrap();
        }
        let ticks = t.last(0).tick - GO_TICK + 24;
        for who in 0..4 {
            let finish = Finish { ticks, strokes: 0, style_strokes: 0, helped: who == 1 };
            t.say(who, ToServer::Finish(finish)).unwrap();
        }
        assert!(t.over().is_some());
        let kept = tray.take();
        assert_eq!(kept.iter().map(|k| (k.player.0[0], k.claim.ticks, k.board.solo)).collect::<Vec<_>>(), [(0, ticks, false)]);
    }

    /// Whoever finishes in the legendary car of a road wins it, also if we take it for a wreck that they have mended.
    #[test]
    fn a_legendary_car_is_won_by_finishing_in_it() {
        let mut won = Vec::new();
        let ruin = broken(&[(Part::Engine, WORST)]);
        for (known, said) in [(broken(&[]), broken(&[])), (ruin, broken(&[])), (ruin, ruin)] {
            let mut t = Table::new(2);
            let road = sim::Road::CoastBends;
            let legend = (0..50).find_map(|seed| {
                let setup = Setup { mode: Mode::Race, road: road.index(), seed, ..t.room().setup };
                t.say(0, ToServer::Setup(setup)).unwrap();
                let traffic = Traffic::new(&t.room().setup);
                (0u16..).take_while(|v| traffic.kind(*v).is_some()).find(|v| traffic.prize(*v) == Some(road.legend()))
            });
            let legend = legend.expect("it comes on two nights of three");
            t.start();
            let seat = &mut t.rooms.rooms.values_mut().next().unwrap().seats[0];
            (seat.ride, seat.last.ride) = (legend, legend);
            seat.last.damage = known;
            t.drive(0, 67).unwrap();
            let last = t.last(0);
            t.say(0, play(State { damage: said, ..moved(State { tick: last.tick + 1, ..last }, |_| {}) })).unwrap();
            assert_eq!(t.last(0).damage, known);
            t.finish(0, 0).unwrap();
            won.push(t.seat(0).result.and_then(|r| r.won));
        }
        let car = Some(sim::Road::CoastBends.legend().index());
        assert_eq!(won, [car, car, None]);
    }

    impl Table {
        fn palace(players: usize) -> Self {
            let mut t = Self::new(players);
            let setup = Setup { road: sim::Road::PuttPalace.index(), mode: Mode::Race, balls: true, carts: true, contact: true, ..t.room().setup };
            t.say(0, ToServer::Setup(setup)).unwrap();
            assert_eq!((t.room().setup.mode, t.room().setup.density), (Mode::Golf, 3));
            t.start();
            t
        }

        fn green(&self) -> Green {
            self.room().green.unwrap()
        }

        /// Lets time pass until this many seconds after the start of the hole.
        fn until(&mut self, seconds: f32) -> u32 {
            let Phase::Playing { start, .. } = self.room().phase else { panic!("over") };
            let tick = self.green().since + (seconds * TICK_RATE as f32) as u32;
            while tick_at(start, self.now) < tick {
                self.now += SECOND / 50;
                self.rooms.tick(self.now);
            }
            tick_at(start, self.now)
        }

        /// Strokes, and then the ball lies this far short of the cup, in meters.
        fn putt(&mut self, who: usize, tick: u32, strokes: u16, short: f32) -> Result<(), Refusal> {
            let map = &sim::putt::holes()[usize::from(self.green().hole)];
            let ball = protocol::Ball::of(&sim::Ball { pos: sim::Vec3 { x: map.cup.0, y: 0.8, s: map.cup.1 - short }, ..sim::Ball::default() });
            let strokes = self.seat(who).round.card.total() + strokes;
            let report = Report { tick, strokes, ball, ..self.ball(who) };
            let state = State { tick, ..self.last(who) };
            self.say(who, ToServer::Play(Play { state: Some(state), ball: Some(report), ..Play::default() }))
        }

        fn sunk(&mut self, who: usize, tick: u32, strokes: u8) -> Result<(), Refusal> {
            let hole = self.green().hole;
            self.say(who, ToServer::Putted(protocol::Putted { hole, strokes, tick, sunk: true, helped: false }))
        }
    }

    #[test]
    fn mini_golf_goes_on_when_all_are_done_and_waits_for_nobody_who_is_not_there() {
        let mut t = Table::palace(3);
        assert!(t.room().players.iter().all(|p| p.car == CarKind::GolfCart.index()));
        for hole in 0..sim::putt::HOLES as u8 {
            assert_eq!(t.green().hole, hole);
            // Whoever comes back with a new world finds their ball and car where the server has them.
            for who in 0..3 {
                let (room, you) = (t.room(), t.seat(who).id);
                let slot = t.seat(who).slot;
                let mut w = sim::World::with_mode(room.setup.seed, 100.0, sim::Mode::Golf).with_road(sim::Road::PuttPalace);
                w = w.with_car(CarKind::GolfCart).with_slot(slot.into());
                protocol::Share::line_up(&room, you, &mut w);
                protocol::Share::default().follow(&room, you, &mut w);
                w.tick = t.green().since;
                w.skip_intro();
                (0..2 * TICK_RATE).any(|_| {
                    w.step(sim::Input::default(), &mut Vec::new());
                    w.putt.unwrap().hole == usize::from(hole)
                });
                assert_eq!(protocol::Ball::of(&w.ball), t.seat(who).teed(hole), "{who} at tee {}", hole + 1);
                assert_eq!(Car::of(&w.car, 0.0, 0.0), t.seat(who).parked(hole));
            }
            let now = t.until(5.0);
            t.putt(0, now, 2, 1.0).unwrap();
            t.sunk(0, now + 10, 2).unwrap();
            // Said twice, and once about a hole that is over.
            t.sunk(0, now + 10, 2).unwrap();
            if hole == 3 {
                // Gone for a while, and out of the car just when it goes on.
                let key = t.seats[1].0.clone();
                t.rooms.disconnected(t.now, &key);
                let last = t.last(0);
                t.now += SECOND;
                t.say(0, play(foot(&last, now + 200, 0, last.position(), Act::Free))).unwrap();
            }
            let now = t.until(12.0);
            if hole == 3 {
                let (code, token) = (t.seats[1].0.code.clone(), t.seat(1).token);
                let at = t.enter("P1", Enter::Resume { code, token }).unwrap();
                let back = t.seats.remove(at);
                t.seats[1] = back;
            }
            t.putt(1, now, 3, 2.0).unwrap();
            t.sunk(1, now, 3).unwrap();
            if hole > 5 {
                // One of them alone is not enough.
                t.say(0, ToServer::GoOn(hole)).unwrap();
                assert!(t.room().players[0].card.eager);
            }
            if hole > 6 {
                t.say(1, ToServer::GoOn(hole)).unwrap();
            }
            // The third one never touches the ball.
            let began = t.green().since;
            let mut waited = 0;
            while t.over().is_none() && t.green().hole == hole {
                t.now += SECOND / 10;
                waited += 1;
                t.rooms.tick(t.now);
            }
            let long = waited as f32 / 10.0;
            // The last ball is seen to drop before the results are up.
            let expected = if hole == 0 { 75.0..85.0 } else if hole == 8 { 13.0..17.0 } else if hole > 6 { 8.0..12.0 } else { 43.0..47.0 };
            assert!(expected.contains(&long), "{hole}: {long}");
            if t.over().is_none() {
                assert!(t.green().since > began);
                assert!(t.room().players.iter().all(|p| p.card.holes == hole + 1));
            }
        }
        let room = t.over().unwrap();
        assert_eq!(room.players.iter().map(|p| p.card.strokes).collect::<Vec<_>>(), [[2; 9], [3; 9], [10; 9]]);
        let results: Vec<Score> = room.players.iter().map(|p| p.result.unwrap()).collect();
        assert_eq!(results.iter().map(|r| (r.holed, r.finish.strokes)).collect::<Vec<_>>(), [(true, 18), (true, 27), (true, 90)]);
        assert!(results[0].finish.ticks < results[1].finish.ticks);
    }

    #[test]
    fn mini_golf_does_not_believe_everything() {
        let kicked = |change: fn(&mut Table, u32) -> Result<(), Refusal>| {
            let mut t = Table::palace(2);
            let now = t.until(8.0);
            change(&mut t, now) == Err(Refusal::Kicked)
        };
        assert!(!kicked(|t, now| t.putt(0, now, 3, 1.0).and_then(|_| t.sunk(0, now, 3))));
        assert!(kicked(|t, now| t.putt(0, now, 3, 1.0).and_then(|_| t.sunk(0, now, 1))), "fewer strokes than we saw");
        fn later(t: &mut Table, now: u32, short: f32) -> Result<(), Refusal> {
            t.putt(0, now - 480, 3, 1.0)?;
            t.putt(0, now, 3, short)
        }
        assert!(!kicked(|t, now| later(t, now, 0.5).and_then(|_| t.sunk(0, now - 470, 3))), "said again, with the ball in the cup");
        assert!(kicked(|t, now| later(t, now, 0.5).and_then(|_| t.sunk(0, now - 900, 3))), "before the last stroke");
        assert!(kicked(|t, now| later(t, now, 4.0).and_then(|_| t.sunk(0, now - 470, 3))), "and it lies beside it");
        assert!(kicked(|t, now| t.putt(0, now, 1, 60.0).and_then(|_| t.sunk(0, now + 24, 1))), "far from the cup");
        assert!(kicked(|t, now| t.sunk(0, now - 79 * TICK_RATE / 10, 1)), "faster than any ball");
        assert!(kicked(|t, now| t.sunk(0, now, 0)));
        assert!(kicked(|t, now| t.sunk(0, now + 2 * TICK_RATE, 2)), "in the future");

        let mut t = Table::palace(2);
        let now = t.until(8.0);
        let before = t.ball(0);
        t.putt(0, now, 0, 20.0).unwrap();
        assert_eq!(t.ball(0), before, "off the tee without a stroke");
        t.putt(0, now, 1, 20.0).unwrap();
        let rests = t.ball(0);
        let mut fast = Report { tick: now + 5 * TICK_RATE / 4, ..rests };
        fast.ball.vs = 30_00;
        t.now += 2 * SECOND;
        t.say(0, ToServer::Play(Play { ball: Some(fast), ..Play::default() })).unwrap();
        assert_eq!(t.ball(0), rests, "a stroke that was not counted");
        // Beside the cup is only who was in it.
        let (cup, tick) = (sim::putt::holes()[0].cup, t.last(1).tick + 24);
        let beside = |s: &State, x: f32| State { tick, body: Body::Driving(Car { x: ((cup.0 + x) * 100.0) as i16, s: (cup.1 * 100.0) as i32, ..Car::default() }), ..*s };
        let start = t.last(1);
        t.say(1, play(beside(&start, 5.0))).unwrap();
        assert_eq!(t.last(1), start, "a jump to the cup");
        // On foot nobody hits anything.
        let last = t.last(0);
        t.say(0, play(foot(&last, last.tick + 60, 0, last.position(), Act::Free))).unwrap();
        let now = t.until(15.0);
        t.say(0, ToServer::Play(Play { ball: Some(Report { tick: now, strokes: 2, ..fast }), ..Play::default() })).unwrap();
        assert_eq!(t.ball(0), rests);
    }

    #[test]
    fn impossible_play_is_refused() {
        let mut t = Table::new(2);
        t.start();
        // Nobody leaves the grid early.
        t.now += SECOND * 5;
        let jump = moved(State { tick: 600, ..t.last(0) }, |c| c.s += 5_00);
        t.say(0, play(jump)).unwrap();
        assert_eq!(t.last(0).tick, 0);
        t.drive(0, 20).unwrap();
        let good = t.last(0);
        let car = |change: fn(&mut Car)| moved(State { tick: good.tick + 10, ..good }, change);
        t.now += SECOND;
        for bad in [
            car(|c| c.s += 100_00),
            car(|c| c.s -= 500_00),
            car(|c| c.speed = 200_00),
            car(|c| c.speed = -200_00),
            car(|c| c.x = 50_00),
            State { tick: 0, ..good },
            State { tick: u32::MAX, ..good },
        ] {
            t.say(0, play(bad)).unwrap();
            assert_eq!(t.last(0), good, "{bad:?}");
        }
        t.say(0, play(car(|c| c.s -= 2_00))).unwrap();
        assert_ne!(t.last(0), good, "driving back is fine");

        let good = t.ball(0);
        let ball = |change: fn(&mut Report)| {
            let mut b = Report { tick: good.tick + 10, ..good };
            change(&mut b);
            ToServer::Play(Play { ball: Some(b), ..Play::default() })
        };
        for bad in [
            ball(|b| b.ball.s += 900_00),
            ball(|b| b.ball.vs = i16::MAX),
            ball(|b| b.ball.y = -500),
            ball(|b| b.tick = u32::MAX),
            ball(|b| b.number = 1),
        ] {
            t.say(0, bad.clone()).unwrap();
            assert_eq!(t.ball(0), good, "{bad:?}");
        }
        t.say(0, ball(|b| b.strokes = 4)).unwrap();
        assert_eq!(t.ball(0).strokes, 4);
        t.say(0, ball(|b| (b.tick, b.strokes) = (b.tick + 10, 3))).unwrap();
        assert_eq!(t.ball(0).strokes, 4, "strokes never go down");
        // Finishing from the middle of the course.
        assert_eq!(t.finish(0, 4), Err(Refusal::Kicked));
        // Cheating on and on ends the connection.
        let bad = moved(State { tick: t.last(0).tick + 1, ..t.last(0) }, |c| c.s += 1000_00);
        assert!((0..100).any(|_| t.say(0, play(bad)) == Err(Refusal::Kicked)));

        // Whoever is stuck on Downhill begins again, and nobody jumps back anywhere else, or on another road.
        let at = |tick: u32, s: f32| State {
            tick,
            body: Body::Driving(Car { s: (s * 100.0) as i32, ..Car::default() }),
            ..State::default()
        };
        let goes = |road, to| plausible(&at(GO_TICK + 100, 900.0), &at(GO_TICK + 124, to), GO_TICK + 124, 95_00 + SPARE_SPEED, road, false, 0).is_some();
        assert!(goes(sim::Road::Downhill, sim::GRID) && !goes(sim::Road::Downhill, 300.0) && !goes(sim::Road::LongDrive, sim::GRID));
        // From one way of the dirt track to the other only where they touch, and there only as far as anybody drives.
        let at = |x: f32, s: f32, tick: u32| State {
            tick,
            body: Body::Driving(Car { x: (x * 100.0) as i16, s: (s * 100.0) as i32, ..Car::default() }),
            ..State::default()
        };
        let goes = |x: f32, from: f32, to: f32| {
            plausible(&at(x, from, GO_TICK + 100), &at(0.0, to, GO_TICK + 124), GO_TICK + 124, 60_00, sim::Road::DivotDowns, false, 0).is_some()
        };
        use sim::dirt::{ASIDE, FORK, SHORT};
        assert!(goes(-ASIDE, FORK - 2.0, SHORT + FORK + 3.0) && !goes(-ASIDE, FORK - 2.0, SHORT + FORK + 60.0));
        assert!(!goes(-ASIDE, FORK - 2.0, SHORT + 1000.0 + FORK + 3.0) && !goes(0.0, 600.0, SHORT + FORK + 220.0) && !goes(0.0, 600.0, SHORT + 9000.0));
    }

    /// Working out what became of old shoves takes time that all rooms share.
    #[test]
    fn only_so_much_is_worked_out_for_anybody_who_shoves() {
        let mut t = Table::new(2);
        t.setup(Mode::Race);
        t.start();
        t.drive(0, 20).unwrap();
        // They stand there, and the nearest one that nobody drives is stopped again and again, each time as long ago as
        // can be.
        let here = t.last(0).position() as f32 / 100.0;
        let tick = t.last(0).tick + 3 * TICK_RATE;
        t.go(tick);
        assert!(t.tell(0, tick, here, None));
        let shove = |t: &mut Table, later: u32| {
            let Phase::Playing { start, .. } = t.room().phase else { panic!() };
            let (now, before) = (tick_at(start, t.now), t.seat(0).replayed);
            let tick = now - 719 + later;
            let vehicle = t.vehicle_at(tick, here);
            let taken = t.shoves(0, None, tick, vehicle) && t.seat(0).replayed != before;
            if taken { now - tick + 1 } else { 0 }
        };
        let steps: u32 = (0..100).map(|later| shove(&mut t, later)).sum();
        assert!((18_000..=20_000).contains(&steps), "{steps}");
        t.now += SECOND;
        assert!(shove(&mut t, 0) > 0, "there is time again");
        assert_eq!(shove(&mut t, 0), 0, "the same once more");
    }

    /// The road is free for whoever drives there, and not for those who say so from somewhere else.
    #[test]
    fn a_shove_counts_only_where_the_car_was() {
        let mut t = Table::new(2);
        t.setup(Mode::Race);
        t.start();
        let grid = t.last(0).position() as f32 / 100.0;
        let place = |tick: u32| grid + (tick - GO_TICK) as f32 / TICK_RATE as f32 * 60.0;
        let mut now = GO_TICK;
        while now < GO_TICK + 8 * TICK_RATE {
            now += 4;
            t.go(now);
            assert!(t.tell(0, now, place(now), None));
        }
        let then = now - 700;
        let far = t.vehicle_at(then, place(then) + 200.0);
        assert!(!t.shoves(0, None, then, far));
        // After three seconds without a word the newest place comes with a shove on the way there.
        let (last, middle) = (t.last(0), now + 360);
        now += 3 * TICK_RATE;
        t.go(now);
        let state = moved(State { tick: now, ..last }, |c| c.s += 180_00);
        let hit = t.vehicle_at(middle, place(middle));
        assert!(t.shoves(0, Some(state), middle, hit) && t.last(0) == state && t.seat(0).strikes == 0);
    }

    /// The introduction and the countdown are no time to drive in, whatever anybody says or keeps to themselves.
    #[test]
    fn nobody_gets_anywhere_before_the_start() {
        let mut t = Table::new(3);
        t.setup(Mode::Race);
        t.start();
        let grid = |t: &Table, who: usize| t.last(who).position() as f32 / 100.0;
        // Bit by bit neither.
        let line = grid(&t, 2);
        for i in 1..=9 {
            t.go(1000 + i);
            t.tell(2, 1000 + i, line + 0.4 * i as f32, None);
        }
        assert!(grid(&t, 2) < line + 0.6);
        t.go(GO_TICK);
        assert!(!t.tell(0, GO_TICK, 720.0, None));
        // Whoever says nothing for longer has the time since then, and nobody is in the way of a late one.
        let (now, there) = (GO_TICK + 3 * TICK_RATE, grid(&t, 1) + 150.0);
        t.go(now);
        assert!(t.tell(1, now, there, None) && t.seat(1).strikes == 0);
        // The end is too far for whoever was never seen on the way, but that is no reason to throw them out.
        t.go(GO_TICK + 26 * TICK_RATE);
        t.say(0, ToServer::Finish(Finish { ticks: 26 * TICK_RATE, strokes: 0, style_strokes: 0, helped: false })).unwrap();
        assert!(t.seat(0).result.is_none());

        let mut t = Table::new(2);
        t.start();
        t.go(GO_TICK);
        let tee = t.ball(0);
        t.tell(0, GO_TICK, grid(&t, 0), Some(2000.0));
        assert_eq!(t.ball(0), tee);
    }

    /// Anybody may hit another one's ball, but they have to be where it is.
    #[test]
    fn a_ball_is_only_hit_where_it_can_be() {
        let mut t = Table::new(2);
        t.setup(Mode::Golf);
        t.start();
        t.drive(1, 20).unwrap();
        let (known, tick) = (t.ball(1), t.last(1).tick);
        let hit = |t: &mut Table, tick: u32, s: i32| {
            let ball = protocol::Ball { y: 80, s, vs: 30_00, ..Default::default() };
            let (mark, owner) = (t.seat(0).heard + 1, t.seats[1].0.player);
            let hits = vec![Hit { mark, owner, report: Report { tick, ball, ..known } }];
            t.say(0, ToServer::Play(Play { hits, ..Play::default() })).unwrap();
        };
        let at_home = t.last(0).position() as f32 / 100.0;
        assert!(t.tell(0, tick, at_home, None));
        hit(&mut t, tick, (at_home * 100.0) as i32);
        assert_eq!(t.ball(1), known, "from the grid");
        // Beside it, and told a little late.
        let now = tick + 6 * TICK_RATE;
        t.go(now);
        assert!(t.tell(0, now, known.ball.s as f32 / 100.0, None));
        t.go(now + 72);
        hit(&mut t, now, known.ball.s);
        assert_eq!((t.ball(1).number, t.seat(0).strikes), (known.number + 1, 0));
    }

    /// Anybody drives on any tires, everybody sees which, and only the usual ones are on the boards.
    #[test]
    fn the_tires_of_a_match_are_fixed_when_it_begins() {
        use sim::Tires;
        let mut t = Table::new(3);
        let tray = t.known();
        t.setup(Mode::Race);
        let on = |tires: Tires| ToServer::Look(Look(vec![], protocol::Dyes::default(), protocol::Tune { tires: tires.index(), ..Default::default() }));
        let seen = |t: &Table| t.room().players.iter().map(|p| p.look.2.tires()).collect::<Vec<_>>();
        t.say(1, on(Tires::Slick)).unwrap();
        t.say(2, ToServer::Car(CarKind::Scooter.index())).unwrap();
        t.say(2, on(Tires::Drift)).unwrap();
        t.start();
        assert_eq!(seen(&t), [Tires::Street, Tires::Slick, Tires::Street], "a bike has none");
        // Before the green light they can still say which car it was about.
        t.go(GO_TICK - 240);
        t.say(1, on(Tires::OffRoad)).unwrap();
        assert_eq!(seen(&t)[1], Tires::OffRoad);
        let speed = CarKind::Scooter.spec().top_speed;
        let grid = [0, 1, 2].map(|who| t.last(who).position() as f32 / 100.0);
        let end = ((2990.0 - grid[2]) / speed) as i32;
        for second in 1..=end {
            let tick = GO_TICK + second as u32 * TICK_RATE;
            t.go(tick);
            (0..3).for_each(|who| assert!(t.tell(who, tick, (grid[who] + second as f32 * speed).min(2999.0), None)));
            // From here on it is too late to look as if they had driven on something else.
            t.say(1, on(Tires::Street)).unwrap();
        }
        assert_eq!(seen(&t)[1], Tires::OffRoad);
        let finish = Finish { ticks: end as u32 * TICK_RATE + 100, strokes: 0, style_strokes: 0, helped: false };
        (0..3).for_each(|who| t.say(who, ToServer::Finish(finish)).unwrap());
        assert!(t.over().unwrap().players.iter().all(|p| p.result.is_some_and(|r| r.holed)), "it counts for the match");
        assert_eq!(tray.take().iter().map(|k| k.player.0[0]).collect::<Vec<_>>(), [0, 2]);
        assert_eq!(seen(&t)[1], Tires::Street, "and next time");
    }

    /// A car that is handed out comes with the usual ones, and a golf cart with those of their own.
    #[test]
    fn only_their_own_car_has_their_tires() {
        use sim::Tires;
        let on = || ToServer::Look(Look(vec![], protocol::Dyes::default(), protocol::Tune { tires: Tires::Drift.index(), ..Default::default() }));
        for (road, carts, theirs) in [(sim::Road::Downhill, false, false), (sim::Road::PuttPalace, true, true), (sim::Road::CarMeet, false, true)] {
            let mut t = Table::new(2);
            t.wait(10.0);
            t.say(0, ToServer::Setup(Setup { road: road.index(), carts, ..t.room().setup })).unwrap();
            t.say(0, on()).unwrap();
            t.start();
            let party = t.rooms.rooms.values_mut().next().unwrap();
            if road == sim::Road::Downhill {
                let seat = &mut party.seats[0];
                seat.playing_in = if seat.car == CarKind::Bus { CarKind::Coupe } else { CarKind::Bus };
                t.say(0, on()).unwrap();
            }
            assert_eq!(t.room().players[0].look.2.tires() == Tires::Drift, theirs, "{road:?}");
        }
    }

    /// The boards of matches go by what the server saw, and by what they drove.
    #[test]
    fn what_nobody_saw_is_on_no_board() {
        let kept = |tray: &Tray| tray.take().iter().map(|k| (k.player.0[0], k.claim.strokes, k.claim.style_strokes)).collect::<Vec<_>>();
        // A race. The first one only says that they are there, and the others drive as fast as a scooter goes. Two of them
        // say that they were quicker than it can be, but one of those had another car for a while.
        let mut t = Table::new(3);
        let tray = t.known();
        t.setup(Mode::Race);
        for (who, car) in [CarKind::Rocket, CarKind::Scooter, CarKind::Scooter].into_iter().enumerate() {
            t.say(who, ToServer::Car(car.index())).unwrap();
        }
        t.start();
        let speed = CarKind::Scooter.spec().boost_top_speed + 3.5;
        let grid = [0, 1, 2].map(|who| t.last(who).position() as f32 / 100.0);
        let end = ((2990.0 - grid[2]) / speed) as i32;
        for second in 1..=end {
            t.go(GO_TICK + second as u32 * TICK_RATE);
            for who in 1..3 {
                if who == 2 && (10..24).contains(&second) {
                    continue;
                }
                if who == 2 && second == 24 {
                    t.rooms.rooms.values_mut().next().unwrap().seats[2].driving = CarKind::Rocket;
                }
                assert!(t.tell(who, GO_TICK + second as u32 * TICK_RATE, (grid[who] + second as f32 * speed).min(2999.0), None), "{who} after {second} s");
            }
        }
        let finish = Finish { ticks: end as u32 * TICK_RATE + 100, strokes: 0, style_strokes: 0, helped: false };
        (0..3).for_each(|who| t.say(who, ToServer::Finish(finish)).unwrap());
        assert!(t.over().unwrap().players.iter().all(|p| p.result.is_some_and(|r| r.holed)));
        assert_eq!(kept(&tray), [(2, 0, 0)]);

        // Golf. One never says anything about their ball, one hits it once and then never again, and two play, of whom one is
        // gone for a while just before the end.
        let mut t = Table::new(4);
        let tray = t.known();
        t.setup(Mode::Golf);
        t.start();
        for second in 1..=52 {
            let (tick, s) = (GO_TICK + second * TICK_RATE, second as f32 * 60.0 - 170.0);
            t.go(tick);
            let ball = [None, Some(50.0).filter(|_| second == 3), Some(s + 40.0), Some(s + 40.0)];
            for (who, ball) in ball.into_iter().enumerate().filter(|b| b.0 != 3 || second < 38) {
                assert!(t.tell(who, tick, s, ball.map(|b| b.min(2990.0))));
            }
        }
        let finish = Finish { ticks: 52 * TICK_RATE + 48, strokes: 1, style_strokes: 3, helped: false };
        (0..4).for_each(|who| t.say(who, ToServer::Finish(finish)).unwrap());
        assert_eq!((0..4).map(|who| t.seat(who).result.is_some()).collect::<Vec<_>>(), [false, true, true, true]);
        t.say(0, ToServer::Leave).unwrap();
        assert_eq!(kept(&tray), [(2, 1, 0), (3, 1, 0)]);
    }

    fn foot(last: &State, tick: u32, x: i16, s: i32, act: Act) -> State {
        let foot = protocol::Foot { x, s, act, ..Default::default() };
        State { tick, body: Body::OnFoot(foot), ..*last }
    }

    /// Three players on foot around a vehicle that stands still. Returns its number
    /// and where it is, in cm.
    fn around_a_car() -> (Table, u16, i16, i32) {
        let mut t = Table::new(3);
        t.setup(Mode::Race);
        t.start();
        // Behind the first one, as other traffic comes through here in the lane on the right.
        let Body::Driving(car) = &mut t.rooms.rooms.values_mut().next().unwrap().seats[2].last.body else { panic!() };
        (car.x, car.s) = ((sim::TEE_X * 100.0) as i16, (sim::GRID * 100.0) as i32 - 13_00);
        for who in 0..3 {
            t.drive(who, 1).unwrap();
        }
        while t.last(0).tick < GO_TICK + 2000 {
            for who in 0..3 {
                t.drive(who, 1).unwrap();
            }
        }
        // The first two line up with player 2, whose car is the one to fight over.
        let Body::Driving(car) = t.last(2).body else { panic!() };
        t.now += SECOND;
        for who in 0..2 {
            let mut last = t.last(who);
            while last.position() != car.s {
                let step = (car.s - last.position()).clamp(-9_00, 9_00);
                let Body::Driving(mine) = last.body else { panic!() };
                let body = Body::Driving(Car { s: mine.s + step, speed: 0, ..mine });
                last = State { tick: last.tick + 40, body, ..last };
                t.say(who, play(last)).unwrap();
                assert_eq!(t.last(who), last);
            }
        }
        let last = t.last(2);
        let still = State { tick: last.tick + 1, body: Body::Driving(Car { speed: 0, ..car }), ..last };
        t.say(2, play(still)).unwrap();
        for (who, side) in [(2, -150), (0, -160), (1, 160)] {
            let last = t.last(who);
            let out = foot(&last, last.tick + 1, car.x + side, car.s, Act::Free);
            t.say(who, play(out)).unwrap();
            assert_eq!(t.last(who), out);
        }
        let ride = t.last(2).ride;
        (t, ride, car.x, car.s)
    }

    fn keeper(t: &Table, vehicle: u16) -> Option<u8> {
        t.rooms.rooms.values().next().unwrap().traffic.as_ref().unwrap().keeper(vehicle)
    }

    /// What each player last heard about a vehicle.
    fn heard(t: &Table, vehicle: u16) -> Vec<Option<protocol::Now>> {
        let about = |n: &protocol::News| n.moves.iter().rfind(|m| m.vehicle == vehicle).map(|m| m.now);
        (0..3).map(|i| t.news(i).iter().rev().find_map(about)).collect()
    }

    #[test]
    fn cheating_on_foot_is_refused() {
        let (mut t, vehicle, x, s) = around_a_car();
        let good = t.last(0);
        let refused = |t: &mut Table, state: State| {
            let before = (t.last(0), t.seat(0).strikes);
            t.say(0, play(state)).unwrap();
            assert_eq!((t.last(0), t.seat(0).strikes), (before.0, before.1 + 1), "{state:?}");
        };
        t.now += SECOND;
        // Too far, too fast, through the wall, into the sky, and without getting in.
        refused(&mut t, foot(&good, good.tick + 10, x, s + 40_00, Act::Free));
        refused(&mut t, foot(&good, good.tick + 10, 14_00, s, Act::Free));
        let mut fast = foot(&good, good.tick + 10, x, s, Act::Free);
        let Body::OnFoot(f) = &mut fast.body else { panic!() };
        f.vs = 30_00;
        refused(&mut t, fast);
        let Body::OnFoot(f) = &mut fast.body else { panic!() };
        (f.vs, f.y) = (0, 90_00);
        refused(&mut t, fast);
        let car = Body::Driving(Car { x, s, ..Car::default() });
        refused(&mut t, State { tick: good.tick + 10, ride: 5, body: car, ..good });
        refused(&mut t, State { tick: good.tick + 10, ride: u16::MAX, body: car, ..good });
        // A little too fast all the time doesn't work either.
        let mut far = 0;
        for i in 1..=120 {
            let at = foot(&good, good.tick + 10 + i * 4, x - 150, s + i as i32 * 50, Act::Free);
            // Trying this for long gets them thrown out, which is fine too.
            let _ = t.say(0, play(at));
            far = far.max(t.last(0).position() - s);
        }
        assert!(far < 20_00 + 22_00, "ran {far} cm in 2 s");
        // Vehicles that are out of reach, or that don't exist.
        for wrong in [vehicle, u16::MAX, 60_000] {
            let last = t.last(0);
            let at = foot(&last, last.tick + 1, x, last.position(), Act::Entering(wrong));
            t.say(0, play(at)).unwrap();
            assert_eq!(keeper(&t, vehicle), None);
        }
        // Nobody can shove traffic about while on foot, however near. The car they left still rolls a little.
        let loose = protocol::Loose { x, s, vs: 40_00, ..Default::default() };
        let shove = protocol::Shove { mark: 1, tick: t.last(1).tick, vehicle, loose };
        t.say(1, ToServer::Play(Play { shoves: vec![shove], ..Play::default() })).unwrap();
        let about = heard(&t, vehicle);
        assert!(!matches!(about[1], Some(protocol::Now::Loose(l)) if l.vs > 5_00), "{about:?}");
    }

    #[test]
    fn whoever_leaves_while_getting_in_leaves_the_car_to_the_others() {
        let (mut t, ride, ..) = around_a_car();
        t.now += SECOND;
        let last = t.last(0);
        let Body::OnFoot(at) = last.body else { panic!() };
        t.say(0, play(foot(&last, last.tick + 100, at.x, at.s, Act::Entering(ride)))).unwrap();
        assert_eq!(keeper(&t, ride), Some(t.seat(0).slot));
        t.say(0, ToServer::Leave).unwrap();
        assert!(t.seat(0).gone && keeper(&t, ride).is_none());
    }

    /// Drives into something terrible and says so.
    fn die(t: &mut Table, who: usize) {
        t.now += SECOND;
        let last = t.last(who);
        let Body::Driving(car) = last.body else { panic!("on foot") };
        let (x, s) = (car.x, car.s + 1_00);
        let foot = protocol::Foot { x, y: 1_20, s, vs: 20_00, vy: 10_00, act: Act::Tumbling, ..Default::default() };
        let wreck = protocol::Wreck { x, s, vs: -5_00, ..Default::default() };
        let state = State { tick: last.tick + 12, deaths: last.deaths + 1, body: Body::Dying(foot, wreck), ..last };
        t.say(who, play(state)).unwrap();
        assert_eq!(t.last(who), state);
    }

    fn ghost(last: &State, after: u32, s: i32, on: Option<u16>) -> State {
        let tick = last.tick + after;
        let (since, x) = match last.body {
            Body::Ghost(g) => (g.since, g.foot.x),
            Body::Dying(foot, _) => (tick, foot.x),
            _ => (tick, 0),
        };
        let foot = protocol::Foot { x, s, ..Default::default() };
        State { tick, body: Body::Ghost(protocol::Haunt { foot, since, on }), ..*last }
    }

    fn back(last: &State, tick: u32, s: i32) -> State {
        let Body::Ghost(g) = last.body else { panic!("{last:?}") };
        State { tick, damage: Default::default(), body: Body::Driving(Car { x: g.foot.x, s, ..Car::default() }), ..*last }
    }

    /// Whoever died while we heard nothing has had no more time than anybody else.
    #[test]
    fn a_death_in_a_gap_gets_nobody_ahead() {
        let mut t = Table::new(2);
        t.setup(Mode::Race);
        t.start();
        let died = |t: &mut Table, who: usize, tick: u32, s: i32| {
            t.go(tick);
            let state = back(&ghost(&t.last(who), 0, 0, None), tick, s);
            t.say(who, play(State { deaths: 1, ..state })).unwrap();
            t.last(who).tick == tick
        };
        assert!(!died(&mut t, 0, GO_TICK + 3 * TICK_RATE / 2, 2000_00));
        while t.last(1).tick < GO_TICK + 5 * TICK_RATE {
            t.drive(1, 1).unwrap();
        }
        let (crash, tick) = (t.last(1).position(), t.last(1).tick + 14 * TICK_RATE);
        assert!(died(&mut t, 1, tick, crash));
        assert_eq!((t.seat(1).strikes, t.seat(1).lives.is_alive()), (0, true));
        // Nor is the way there counted twice.
        assert!(!died(&mut t, 0, tick, 2200_00));
    }

    #[test]
    fn the_third_death_is_the_end_and_the_match_waits_for_everybody_else() {
        let mut t = Table::new(2);
        t.setup(Mode::Race);
        t.start();
        while t.last(0).tick < GO_TICK + 3 * TICK_RATE {
            (0..2).for_each(|who| t.drive(who, 1).unwrap());
        }
        for death in 1..=sim::LIVES {
            die(&mut t, 0);
            let lying = t.last(0);
            // Past the finish, as far as that goes.
            let up = ghost(&lying, sim::SKIP_AFTER, lying.position(), None);
            t.now += 14 * SECOND;
            t.say(0, play(up)).unwrap();
            assert_eq!(t.last(0), up);
            // Ghosts don't finish.
            let ticks = up.tick - GO_TICK + 24;
            t.say(0, ToServer::Finish(Finish { ticks, strokes: 0, style_strokes: 0, helped: false })).unwrap();
            let result = t.room().players[0].result;
            assert_eq!(result.map(|r| r.holed), (death == sim::LIVES).then_some(false));
            let again = back(&up, up.tick + sim::HAUNT, up.position());
            t.say(0, play(again)).unwrap();
            assert_eq!(t.seat(0).lives.is_alive(), death < sim::LIVES);
        }
        assert!(matches!(t.room().phase, Phase::Playing { .. }), "the other one still drives");
        // Whoever is out can go on riding along, also after losing the connection.
        let Greeting::Welcome { token, .. } = welcome(&t.seats[0].1) else { panic!() };
        let key = t.seats[0].0.clone();
        t.rooms.disconnected(t.now, &key);
        let back = t.enter("", Enter::Resume { code: key.code.clone(), token }).unwrap();
        let last = t.last(back);
        let on = ghost(&last, 12, last.position() + 40, None);
        t.say(back, play(on)).unwrap();
        assert_eq!(t.last(back), on);
        assert_eq!(t.room().players[0].deaths, sim::LIVES);
        // The last one leaves the race the same way, without ever getting up again.
        for _ in 1..sim::LIVES {
            die(&mut t, 1);
            t.now += 14 * SECOND;
            let lying = t.last(1);
            let up = ghost(&lying, sim::SKIP_AFTER, lying.position(), None);
            t.say(1, play(up)).unwrap();
            let again = self::back(&up, up.tick + sim::HAUNT, up.position());
            t.say(1, play(again)).unwrap();
        }
        die(&mut t, 1);
        t.wait(15.0);
        assert!(t.over().unwrap().players.iter().all(|p| !p.result.unwrap().holed));
    }

    fn broken(parts: &[(Part, u8)]) -> protocol::Damage {
        let mut damage = sim::Damage::default();
        for &(part, level) in parts {
            damage.set(part, level);
        }
        protocol::Damage(damage)
    }

    #[test]
    fn repairs_take_their_time_and_a_hand_on_the_part() {
        let (mut t, vehicle, x, s) = around_a_car();
        // Player 2 owns the car, which stands with a flat and a hurt engine.
        let hurt = broken(&[(Part::FrontLeft, 80), (Part::Engine, 60)]);
        let room = t.rooms.rooms.values_mut().next().unwrap();
        room.traffic.as_mut().unwrap().mend(vehicle, hurt.0);
        let half = sim::CarKind::default().spec().half_length;
        let wheel = s + (half * 62.0) as i32;
        let step = |t: &mut Table, steps: u32, at: i32, act: Act, damage: protocol::Damage| {
            let last = t.last(2);
            t.now += steps as u64 * SECOND / TICK_RATE as u64;
            t.say(2, play(State { damage, ..foot(&last, last.tick + steps, x - 150, at, act) })).unwrap();
            (t.last(2).damage, t.seat(2).strikes)
        };
        let flat_fixed = broken(&[(Part::Engine, 60)]);
        assert_eq!(step(&mut t, 24, s, Act::Free, hurt), (hurt, 0));
        assert_eq!(step(&mut t, 48, wheel, Act::Free, hurt), (hurt, 0));
        heard(&t, vehicle);
        // At once.
        assert_eq!(step(&mut t, 24, wheel, Act::Free, flat_fixed), (hurt, 1));
        // Everyone, the cheat too, is told how it really is.
        for now in heard(&t, vehicle) {
            assert!(matches!(now, Some(protocol::Now::Loose(l)) if l.empty.unwrap().damage == hurt), "{now:?}");
        }
        step(&mut t, 24, wheel, Act::Fixing, hurt);
        // After a second at work.
        for _ in 0..10 {
            step(&mut t, 24, wheel, Act::Fixing, hurt);
        }
        assert_eq!(step(&mut t, 4, wheel, Act::Fixing, flat_fixed), (hurt, 2));
        // The right time, but the wrong part, and then one that is only half mended.
        let needed = Part::FrontLeft.fix_seconds(80) + 0.05;
        for _ in 0..((needed - 1.0) * 10.0) as u32 {
            step(&mut t, 24, wheel, Act::Fixing, hurt);
        }
        assert_eq!(step(&mut t, 4, wheel, Act::Fixing, broken(&[(Part::FrontLeft, 80)])), (hurt, 3));
        assert_eq!(step(&mut t, 4, wheel, Act::Fixing, broken(&[(Part::FrontLeft, 20), (Part::Engine, 60)])), (hurt, 4));
        assert_eq!(step(&mut t, 4, wheel, Act::Fixing, flat_fixed), (flat_fixed, 4), "honest work");
        for now in heard(&t, vehicle) {
            assert!(matches!(now, Some(protocol::Now::Loose(l)) if l.empty.unwrap().damage == flat_fixed), "{now:?}");
        }
        // That used up the time, so the engine needs its own.
        assert_eq!(step(&mut t, 4, s + (half * 100.0) as i32, Act::Fixing, broken(&[])), (flat_fixed, 5));
        // Whoever takes it has the hurt engine too, whatever they say.
        let last = t.last(0);
        t.say(0, play(foot(&last, last.tick + 1, x - 160, s, Act::Entering(vehicle)))).unwrap();
        assert_eq!(keeper(&t, vehicle), Some(0));
        let last = t.last(0);
        let car = Body::Driving(Car { x, s, ..Car::default() });
        t.say(0, play(State { tick: last.tick + 1, ride: vehicle, damage: broken(&[]), deaths: 0, run: protocol::Run::default(), gaze: protocol::Gaze::default(), body: car })).unwrap();
        assert_eq!((t.last(0).damage, t.seat(0).ride, t.seat(0).strikes), (flat_fixed, vehicle, 1));
    }

    /// Everything waiting for this player, as they would get it.
    fn drain(t: &Table, who: usize) -> Vec<protocol::ToClient> {
        let mut all = Vec::new();
        while let crate::outbox::Next::Send(bytes) = t.seats[who].1.next(Instant::now()) {
            all.extend(protocol::decode_to_client(&bytes));
        }
        all
    }

    /// Whose signals were sent, and how often the whole room was.
    fn signals(t: &Table, who: usize) -> (Vec<Vec<(u8, Signal)>>, usize) {
        let (mut told, mut rooms) = (Vec::new(), 0);
        for message in drain(t, who) {
            match message {
                protocol::ToClient::Signals(all) => told.push(all),
                protocol::ToClient::Room(_) => rooms += 1,
                _ => {}
            }
        }
        (told, rooms)
    }

    /// Both players ask, and the answers of the second are this late, in microseconds. Both also cheat.
    fn echoes(t: &mut Table, seconds: u32, late: u64) {
        for _ in 0..seconds {
            let asked = t.now;
            (0..2).for_each(|who| t.say(who, ToServer::Ping(0)).unwrap());
            t.now += 40_000;
            // Neither said twice nor made up does it count.
            (0..3).for_each(|_| t.say(0, ToServer::Echo(asked)).unwrap());
            (0..5).for_each(|early| t.say(1, ToServer::Echo(t.now - early)).unwrap());
            t.now += late - 40_000;
            t.say(1, ToServer::Echo(asked)).unwrap();
            t.now = asked + SECOND;
            t.rooms.tick(t.now);
        }
    }

    #[test]
    fn signals_are_told_only_when_they_change_and_keep_nobody_awake() {
        let mut t = Table::new(2);
        t.say(0, ToServer::Bots(Bots { count: 1, skill: Skill::Easy })).unwrap();
        let config = Config { away: std::time::Duration::from_secs(40), ..(*t.rooms.config).clone() };
        t.rooms.config = Arc::new(config);
        (0..2).for_each(|who| drop(signals(&t, who)));
        echoes(&mut t, 3, 300_000);
        assert_eq!([0, 1].map(|who| t.seat(who).answers.count()), [3, 3], "only the first true answer to each counts");
        echoes(&mut t, 7, 300_000);
        let ids = [0, 1].map(|who| t.seats[who].0.player);
        let all = vec![(ids[0], Signal::Good), (ids[1], Signal::Poor { tens: 30 })];
        assert_eq!([0, 1].map(|who| signals(&t, who).0), [vec![all.clone()], vec![all.clone()]]);
        echoes(&mut t, 20, 310_000);
        assert_eq!(signals(&t, 0), (vec![], 0));
        assert!(!t.seat(1).away);
        echoes(&mut t, 20, 310_000);
        assert!(t.seat(1).away, "a game that answers by itself is nobody who does something");
        // Whoever comes later hears of it at once, and nobody hears more of one who is gone.
        let late = t.enter("Late", t_join(&t)).unwrap();
        assert_eq!(signals(&t, late).0, [all]);
        let key = t.seats[1].0.clone();
        t.rooms.disconnected(t.now, &key);
        t.wait(1.0);
        assert_eq!(signals(&t, late).0, [[(ids[0], Signal::Good)]]);
    }

    fn lines(t: &Table, who: usize) -> Vec<Line> {
        let line = |m| if let protocol::ToClient::Chat(line) = m { Some(line) } else { None };
        drain(t, who).into_iter().filter_map(line).collect()
    }

    fn t_join(t: &Table) -> Enter {
        join(&t.seats[0].0.code, "")
    }

    /// A server with one open lobby of its own and one that is locked.
    fn owned() -> Table {
        let text = r#"{"max_player_lobbies": 2, "lobbies": [
            {"name": "Coast", "course": "Coast Bends", "mode": "race", "voice": "nearby"},
            {"name": "Club", "course": "Long Drive", "password": "Tee"}]}"#;
        let config = Config::default().read(text).unwrap();
        Table { rooms: Rooms::new(config), now: SECOND, seats: vec![], password: Password::default(), from: None }
    }

    #[test]
    fn six_can_race_and_four_can_play_the_rest() {
        let mut t = Table::new(1);
        let code = t.seats[0].0.code.clone();
        t.setup(Mode::Race);
        for i in 1..6 {
            t.enter(&format!("P{i}"), join(&code, "")).unwrap();
        }
        assert_eq!(t.enter("Late", join(&code, "")), Err(Refusal::RoomFull));
        t.setup(Mode::Golf);
        assert_eq!((t.notice(0), t.room().setup.mode), (Some(Notice::TooMany), Mode::Race));
        t.start();
        let mut slots: Vec<u8> = t.room().players.iter().map(|p| p.slot).collect();
        slots.sort();
        assert_eq!(slots, [0, 1, 2, 3, 4, 5]);
        let mut t = Table::new(4);
        t.setup(Mode::Golf);
        assert_eq!((t.notice(0), t.room().seats), (None, 4));
        assert_eq!(t.enter("Late", join(&t.seats[0].0.code.clone(), "")), Err(Refusal::RoomFull));
    }

    #[test]
    fn the_list_shows_what_is_there_and_no_secrets() {
        let mut t = owned();
        let names = |t: &Table| t.rooms.list().lobbies.iter().map(|l| l.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&t), ["Coast", "Club"]);
        t.enter("Ann", create("  Ann's\u{0} place ", "secret")).unwrap();
        t.enter("Bob", create("\u{200b}", "")).unwrap();
        let bob = t.seats[1].0.code.clone();
        t.enter("Cid", join(&bob, "")).unwrap();
        let list = t.rooms.list();
        // The one that is nearly full is the best to join.
        assert_eq!(names(&t), ["Coast", "Club", "Bob's lobby", "Ann's place"]);
        assert!(!list.may_create, "two are enough here");
        assert_eq!(t.enter("Dan", create("", "")), Err(Refusal::ServerFull));
        let about = |i: usize| (&list.lobbies[i], list.lobbies[i].players, list.lobbies[i].locked);
        assert!(matches!(about(0), (Lobby { mode: Mode::Race, road: 1, permanent: true, .. }, 0, false)));
        assert!(matches!(about(1), (Lobby { mode: Mode::Golf, road: 0, .. }, 0, true)));
        assert!(matches!(about(2), (Lobby { permanent: false, playing: false, .. }, 2, false)));
        assert!(about(3).2);
        let bytes = protocol::encode_lobbies(&list);
        assert_eq!(protocol::decode_lobbies(&bytes), Ok(list.clone()));
        let room = format!("{:?} {list:?}", t.room());
        for secret in ["secret", "Tee"] {
            assert!(!room.contains(secret));
            assert!(!bytes.windows(secret.len()).any(|w| w == secret.as_bytes()));
            let sent = t.seats.iter().map(|s| s.1.next(Instant::now()));
            for next in sent.collect::<Vec<_>>() {
                let crate::outbox::Next::Send(bytes) = next else { continue };
                assert!(!bytes.windows(secret.len()).any(|w| w == secret.as_bytes()));
            }
        }
        // When everyone leaves, only the server's own remain.
        for i in 0..3 {
            t.say(i, ToServer::Leave).unwrap();
        }
        assert_eq!((names(&t), t.rooms.list().may_create), (vec!["Coast".into(), "Club".into()], true));

        let config = Config { may_create: false, ..(*t.rooms.config).clone() };
        let mut t = Table { rooms: Rooms::new(config), now: SECOND, seats: vec![], password: Password::default(), from: None };
        assert_eq!(t.enter("Ann", create("", "")), Err(Refusal::NoCreating));
        // Hundreds of lobbies still make one list.
        let mut t = Table { rooms: Rooms::new(Config::default()), now: SECOND, seats: vec![], password: Password::default(), from: None };
        for _ in 0..130 {
            t.enter("Ann", create("", "")).unwrap();
        }
        let list = t.rooms.list();
        assert_eq!((list.lobbies.len(), list.more), (MAX_LISTED, 30));
    }

    #[test]
    fn a_locked_server_shows_and_opens_nothing_without_its_password() {
        let config = Config { password: Password("open sesame".into()), ..(*owned().rooms.config).clone() };
        let config = config.read(r#"{"name": "Garage", "welcome": "Hi", "password": "open sesame",
            "lobbies": [{"name": "Club", "course": "Long Drive", "password": "Tee"}]}"#).unwrap();
        let mut t = Table { rooms: Rooms::new(config), now: SECOND, seats: vec![], password: Password::default(), from: None };
        let club = t.rooms.list().lobbies[0].code.clone();
        let outside = t.rooms.outside(Gate::Locked);
        assert_eq!((outside.house.name.as_str(), outside.house.welcome.as_str()), ("Garage", ""));
        assert!(outside.lobbies.is_empty() && !outside.may_create && outside.max_players == 0);
        // Not even whether there is such a lobby.
        for enter in [create("", ""), join(&club, "Tee"), join("AAAAA", "")] {
            for wrong in ["", "open", "Open sesame"] {
                t.password = Password(wrong.into());
                assert_eq!(t.enter("Ann", enter.clone()), Err(Refusal::ServerLocked));
            }
        }
        t.password = Password("open sesame".into());
        t.enter("Ann", create("", "")).unwrap();
        assert_eq!(t.enter("Bob", join(&club, "")), Err(Refusal::NeedsPassword));
        t.enter("Bob", join(&club, "Tee")).unwrap();
        let Greeting::Welcome { token, house, .. } = welcome(&t.seats[1].1) else { panic!() };
        assert_eq!(house.welcome, "Hi");
        // Coming back works without, and too many wrong guesses close the door.
        t.password = Password::default();
        t.enter("Bob", Enter::Resume { code: club, token }).unwrap();
        let password = Password("open sesame".into());
        let hello = Hello { name: "X".into(), car: 0, look: Look::default(), password, enter: create("", "") };
        assert_eq!(t.rooms.enter(t.now, HOME, hello, false, Arc::default()), Err(Refusal::TooManyGuesses));
    }

    /// A changed game may send any color. Nobody gets to see one that is taken.
    #[test]
    fn nobody_wears_the_red_of_tail_lights() {
        let red = || Look(vec![], protocol::Dyes(vec![(0, [0xF0, 0x20, 0x2A]), (13, [0x40, 0x9A, 0xA4])]), protocol::Tune::default());
        let is_fine = |room: Room| {
            let dyes = &room.players.last().unwrap().look.1;
            protocol::dye::is_allowed(dyes.get(0).unwrap()) && dyes.get(13) == Some(0x409AA4)
        };
        let mut t = Table::new(1);
        t.say(0, ToServer::Look(red())).unwrap();
        assert!(is_fine(t.room()));
        let enter = join(&t.room().code, "");
        let hello = Hello { name: "Bob".into(), car: 0, look: red(), password: t.password.clone(), enter };
        t.rooms.enter(t.now, HOME, hello, true, Arc::default()).unwrap();
        assert!(t.room().players.len() == 2 && is_fine(t.room()));
    }

    #[test]
    fn a_seat_is_only_kept_for_whoever_can_come_back() {
        let mut t = Table::new(1);
        let code = t.room().code;
        for heard in [false, true] {
            let who = t.enter("New", join(&code, "")).unwrap();
            if heard {
                t.say(who, ToServer::Ping(0)).unwrap();
            }
            let key = t.seats[who].0.clone();
            t.rooms.disconnected(t.now, &key);
            assert_eq!(t.room().players.len(), 1 + usize::from(heard));
        }
    }

    #[test]
    fn nobody_floods_the_others_with_rooms() {
        let mut t = Table::new(3);
        t.wait(1.0);
        while let crate::outbox::Next::Send(_) = t.seats[1].1.next(Instant::now()) {}
        let (mut sent, mut ready) = (0, false);
        // For a second, as fast as the connection takes it.
        for i in 0..250 {
            t.now += 4_000;
            ready = !ready;
            t.say(0, ToServer::Ready(ready)).unwrap();
            if i % 4 == 0 {
                t.rooms.tick(t.now);
            }
            while let crate::outbox::Next::Send(_) = t.seats[1].1.next(Instant::now()) {
                sent += 1;
            }
        }
        assert!((5..=11).contains(&sent), "{sent}");
        // The last word gets there all the same.
        t.say(0, ToServer::Ready(true)).unwrap();
        t.wait(0.3);
        assert!(!t.party().late && t.party().told.as_ref().unwrap().0.players[0].ready);
    }

    #[test]
    fn a_report_has_the_chat_and_only_the_one_who_made_it_hears_of_it() {
        let folder = std::env::temp_dir().join(format!("zoomer-told-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let reports = Arc::new(Reports::open(&folder.join("boards.db"), Password("a long password".into()), 0, None).unwrap());
        let mut t = Table::new(3);
        let complain = |t: &mut Table, about: u8| t.say(0, ToServer::Complain { about, why: Why::Insults }).unwrap();
        complain(&mut t, 1);
        assert_eq!(t.notice(0), Some(Notice::NotHere), "nobody would read it");
        t.rooms = std::mem::replace(&mut t.rooms, Rooms::new(Config::default())).with_reports(Some(reports.clone()));
        for i in 0..14 {
            t.say(1, ToServer::Say(Say::Text(format!("rude {i}")))).unwrap();
            t.wait(3.0);
        }
        complain(&mut t, 1);
        assert_eq!((t.notice(0), t.notice(1)), (Some(Notice::Reported(1)), None));
        // Once is enough, and nobody can say it about themselves or about somebody who isn't there.
        t.wait(3.0);
        for (about, answer) in [(1, Notice::Reported(1)), (0, Notice::NotNow), (9, Notice::NotNow)] {
            complain(&mut t, about);
            assert_eq!(t.notice(0), Some(answer));
        }
        let told = reports.book().reports;
        assert!(told.len() == 1 && told[0].why == "Insults" && (told[0].road, told[0].kind) == (Some(0), Some(0)), "{told:?}");
        let said: Vec<_> = told[0].chat.iter().map(|l| (l.name.as_str(), l.text.as_str(), l.theirs)).collect();
        assert!(said.len() == reports::LINES && said[0] == ("P1", "rude 4", true) && said[9] == ("P1", "rude 13", true), "{said:?}");
        // Whoever is banned has to go, and can't come back from anywhere.
        let key = |t: &mut Table, seat: usize| {
            let (code, token) = (t.seats[seat].0.code.clone(), t.seat(seat).token);
            t.rooms.recognize(&code, &token, [5; 16], t.now);
        };
        let told = |t: &Table, seat: usize, why: Refusal| {
            while let crate::outbox::Next::Send(_) = t.seats[seat].1.next(Instant::now()) {}
            t.seats[seat].1.next(Instant::now()) == crate::outbox::Next::SendAndClose(protocol::encode(&protocol::ToClient::Closed(why)))
        };
        key(&mut t, 2);
        complain(&mut t, 2);
        assert_eq!(t.notice(0), Some(Notice::Reported(2)));
        let reports::Effect::Out(who, why) = reports.follow(&reports::Order::Ban { who: [5; 16], days: 0, why: None }) else { panic!() };
        assert_eq!(why, Refusal::BannedFor { why: Why::Insults as u8, month: 0, day: 0 });
        t.rooms.put_out(who, t.now, why);
        // A game of 0.5.1 only reads that it is banned.
        assert!(told(&t, 2, Refusal::Banned) && t.room().players.len() == 2);
        t.from = Some(9);
        let again = t.enter_knowing("Else", join(&t.room().code, "")).unwrap();
        key(&mut t, again);
        assert!(told(&t, again, why) && t.room().players.len() == 2);
        // The clerk may still be writing.
        (0..200).any(|_| std::fs::remove_dir_all(&folder).is_ok() || { std::thread::sleep(std::time::Duration::from_millis(10)); false });
    }

    #[test]
    fn whoever_is_muted_plays_on_unheard_and_stays_so_after_coming_back() {
        let folder = std::env::temp_dir().join(format!("zoomer-muted-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let reports = Arc::new(Reports::open(&folder.join("boards.db"), Password("a long password".into()), 0, None).unwrap());
        let mut t = Table::new(2);
        t.rooms = std::mem::replace(&mut t.rooms, Rooms::new(Config::default())).with_reports(Some(reports.clone()));
        let who = [5; 16];
        let key = |t: &mut Table, seat: usize| {
            let (code, token) = (t.seats[seat].0.code.clone(), t.seat(seat).token);
            t.rooms.recognize(&code, &token, who, t.now);
        };
        let talk = |t: &mut Table, seat: usize, text: &str| {
            t.wait(3.0);
            t.say(seat, ToServer::Say(Say::Text(text.into()))).unwrap();
            let frame = Spoken { from: 0, number: 1, last: false, sound: Arc::from([1u8].as_slice()) };
            let key = t.seats[seat].0.clone();
            t.rooms.speak(t.now, &key, frame);
        };
        let ears = |t: &mut Table, seat: usize| {
            let listen = Listen { code: t.seats[seat].0.code.clone(), token: t.seat(seat).token };
            t.rooms.listen(&listen).unwrap().1
        };
        let heard = ears(&mut t, 0);
        key(&mut t, 1);
        talk(&mut t, 1, "hello");
        assert!(lines(&t, 0).len() == 1 && heard.take(Instant::now()).len() == 1);
        // It starts at once for whoever is here, who reads why and until when, once, and nobody else does.
        let reports::Effect::Muted(_, muted) = reports.follow(&reports::Order::Mute { who, days: 7, why: Some(Why::Insults as u8) }) else { panic!() };
        t.rooms.mute(who, &muted);
        let theirs = lines(&t, 1);
        assert!(theirs.len() == 2 && theirs[1].name == SERVER && theirs[1].from == NOBODY && theirs[1].is_sane(), "{theirs:?}");
        assert!(theirs[1].say.text().starts_with("Muted for insults until ") && theirs[1].say.text().ends_with(". Chat and voice are off for you."));
        for _ in 0..3 {
            talk(&mut t, 1, "you all drive like garbage");
            t.say(1, ToServer::Say(Say::Phrase(1))).unwrap();
        }
        assert!(lines(&t, 0).is_empty() && lines(&t, 1).is_empty() && heard.take(Instant::now()).is_empty());
        // They go on playing, and hear the others.
        talk(&mut t, 0, "anybody there?");
        assert!(lines(&t, 1).len() == 1 && lines(&t, 0).len() == 1 && t.room().players.len() == 2);
        // Under another name, from another address and in a new seat it is the same, as it goes by the friend code.
        t.say(1, ToServer::Leave).unwrap();
        t.from = Some(9);
        let again = t.enter("Somebody else", join(&t.room().code, "")).unwrap();
        lines(&t, again);
        key(&mut t, again);
        talk(&mut t, again, "back again");
        let theirs = lines(&t, again);
        let (others, sound) = (lines(&t, 0), heard.take(Instant::now()).len());
        assert!(others.is_empty() && sound == 0 && theirs.len() == 1 && theirs[0].name == SERVER, "{theirs:?} {others:?} {sound}");
        // Until the owner takes it back.
        assert_eq!(reports.follow(&reports::Order::Unmute(who)), reports::Effect::Unmuted(who));
        t.rooms.unmute(who);
        talk(&mut t, again, "sorry");
        assert!(lines(&t, 0).len() == 1 && heard.take(Instant::now()).len() == 1);
        (0..200).any(|_| std::fs::remove_dir_all(&folder).is_ok() || { std::thread::sleep(std::time::Duration::from_millis(10)); false });
    }

    #[test]
    fn the_owner_writes_to_everybody_and_closes_a_lobby_and_nobody_else_is_the_server() {
        let preset = Preset { name: "Coast race".into(), ..Config::default().read(r#"{"lobbies": [{"name": "x", "course": "Coast Bends", "mode": "race"}]}"#).unwrap().lobbies[0].clone() };
        let mut t = Table { rooms: Rooms::new(Config { lobbies: vec![preset], ..Config::default() }), now: SECOND, seats: vec![], password: Password::default(), from: None };
        let fixed = t.rooms.rooms.keys().next().unwrap().clone();
        t.enter("P0", create("buy <gold>", "")).unwrap();
        t.enter("P1", join(&t.seats[0].0.code.clone(), "")).unwrap();
        // However they spell it.
        for (i, name) in ["Server", "SERVER", " s e r v e r ", "[Server]", "Serv3r"].into_iter().enumerate() {
            t.enter(name, join(&fixed, "")).unwrap();
            let called = &t.rooms.rooms[&fixed].seats[i].name;
            assert_eq!(called.starts_with("Player"), i < 4, "{called}");
        }
        (0..t.seats.len()).for_each(|i| drop(lines(&t, i)));
        assert_eq!(t.rooms.tell_all("Update in 10 minutes"), 7);
        for i in 0..t.seats.len() {
            let line = lines(&t, i).pop().unwrap();
            assert!(line.is_sane() && (line.name.as_str(), line.from, line.say.text()) == (SERVER, NOBODY, "Update in 10 minutes"));
        }
        // What the owner sees of them, and only theirs can be closed.
        let here = t.rooms.look();
        let seen: Vec<_> = MODES.iter().enumerate().map(|(kind, _)| here.lobbies.iter().filter(|l| l.kind == kind).map(|l| (l.name.as_str(), l.players, l.fixed)).collect::<Vec<_>>()).collect();
        assert!(here.players == 7 && seen[0] == [("buy <gold>", 2, false)] && seen[1] == [("Coast race", 5, true)], "{seen:?}");
        assert_eq!((t.rooms.close(&fixed), t.rooms.close("NOSUCH")), (None, None));
        let code = t.seats[0].0.code.clone();
        assert_eq!((t.rooms.close(&code).as_deref(), t.rooms.close(&code)), (Some("buy <gold>"), None));
        assert!(t.seats[0].1.next(Instant::now()) == crate::outbox::Next::SendAndClose(protocol::encode(&protocol::ToClient::Closed(Refusal::LetGo))));
        assert!(t.rooms.look().players == 5 && t.say(0, ToServer::Ready(true)) == Err(Refusal::Expired));
    }

    #[test]
    fn voices_reach_those_who_may_hear_them() {
        let mut t = Table::new(3);
        let listen = |t: &mut Table, who: usize| {
            let token = t.seat(who).token;
            t.rooms.listen(&Listen { code: t.seats[who].0.code.clone(), token })
        };
        assert!(t.rooms.listen(&Listen { code: t.seats[0].0.code.clone(), token: [0; 16] }).is_none());
        let ears: Vec<Arc<Voicebox>> = (0..3).map(|i| listen(&mut t, i).unwrap().1).collect();
        // Who hears it when this one says something.
        let heard = |t: &mut Table, who: usize| -> Vec<u8> {
            // They say they are somebody else.
            let frame = Spoken { from: 77, number: 1, last: false, sound: [1, 2].into() };
            let key = t.seats[who].0.clone();
            t.rooms.speak(t.now, &key, frame);
            let heard: Vec<_> = ears.iter().map(|e| e.take(Instant::now())).collect();
            assert!(heard.iter().flatten().all(|f| f.from == key.player && f.sound[..] == [1, 2]));
            (0..3).filter(|&i| !heard[i as usize].is_empty()).collect()
        };
        assert_eq!(heard(&mut t, 0), [1, 2]);
        for (hear, near, far) in [
            (Hear::Natural, vec![0, 2], vec![0, 2]),
            (Hear::All, vec![0, 2], vec![0, 2]),
            (Hear::Nearby, vec![0, 2], vec![2]),
            (Hear::Off, vec![], vec![]),
        ] {
            t.say(0, ToServer::Hear(hear)).unwrap();
            t.start();
            assert_eq!(heard(&mut t, 1), near, "{hear:?} on the grid");
            t.drive(0, 20).unwrap();
            assert_eq!(heard(&mut t, 1), far, "{hear:?} far apart");
            let everyone = matches!(hear, Hear::Natural | Hear::All);
            if !everyone {
                t.say(1, ToServer::Emote(Some(protocol::LOUDSPEAKER))).unwrap();
                assert_eq!(heard(&mut t, 1), near, "{hear:?} through a loudspeaker");
                t.say(1, ToServer::Emote(None)).unwrap();
                assert_eq!(heard(&mut t, 1), far, "{hear:?} once it is off");
            }
            // Someone who has to wait only talks with those who wait too, unless everyone hears everyone.
            let late = t.enter("Late", t_join(&t)).unwrap();
            assert_eq!(heard(&mut t, late), if everyone { vec![0, 1, 2] } else { vec![] });
            t.say(late, ToServer::Leave).unwrap();
            t.seats.pop();
            // Two are done and look on, also side by side with the one who still drives.
            for who in [1, 2] {
                t.rooms.rooms.values_mut().next().unwrap().seats[who].give_up(GO_TICK);
            }
            assert_eq!(heard(&mut t, 1), if everyone { vec![0, 2] } else if hear == Hear::Nearby { vec![2] } else { vec![] }, "{hear:?} after the finish");
            assert_eq!(heard(&mut t, 0), if everyone { vec![1, 2] } else { vec![] }, "{hear:?} to those who are done");
            // The host changes it in the middle of the match.
            t.say(0, ToServer::Hear(Hear::Off)).unwrap();
            assert_eq!(heard(&mut t, 1).len(), 0);
            t.say(0, ToServer::Hear(Hear::Natural)).unwrap();
            assert_eq!(heard(&mut t, 1), [0, 2]);
            t.say(0, ToServer::Hear(hear)).unwrap();
            // Until the time for the match is up.
            t.wait(620.0);
            assert_eq!(heard(&mut t, 1), [0, 2], "everyone at the results");
        }
        // One pair of ears each, and none for those who left.
        let again = listen(&mut t, 0).unwrap().1;
        assert!(ears[0].is_closed() && !again.is_closed() && !ears[1].is_closed());
        t.say(1, ToServer::Leave).unwrap();
        assert!(ears[1].is_closed());
        drop(t);
        assert!(again.is_closed());
    }

    #[test]
    fn nobody_can_flood_the_chat() {
        let mut t = Table::new(2);
        drain(&t, 1);
        for _ in 0..200 {
            t.say(0, ToServer::Say(Say::Phrase(0))).unwrap();
        }
        assert_eq!(t.notice(0), Some(Notice::TooChatty));
        // The other one is not held up by that.
        t.say(1, ToServer::Say(Say::Phrase(2))).unwrap();
        let from: Vec<u8> = lines(&t, 1).iter().map(|l| l.from).collect();
        assert_eq!(from, [0, 0, 0, 0, 0, 1]);
        t.wait(3.0);
        for _ in 0..200 {
            t.say(0, ToServer::Say(Say::Phrase(0))).unwrap();
        }
        assert_eq!(lines(&t, 1).len(), 2);
    }

    fn welcome(outbox: &Outbox) -> Greeting {
        let crate::outbox::Next::Send(bytes) = outbox.next(Instant::now()) else { panic!() };
        protocol::decode_greeting(&bytes).unwrap()
    }

    #[test]
    fn whoever_is_blocked_stays_out_and_neither_hears_nor_is_heard() {
        let mut t = Table::new(3);
        let code = t.room().code;
        let key = |t: &mut Table, seat: usize, who: Who| {
            let token = t.seat(seat).token;
            t.rooms.recognize(&code, &token, who, t.now);
        };
        let shun = |t: &mut Table, seat: usize, who: Who| {
            let shades = vec![shade(&t.seat(seat).token, Code(who))];
            t.say(seat, ToServer::Shun(shades)).unwrap();
        };
        key(&mut t, 1, [1; 16]);
        key(&mut t, 2, [2; 16]);
        shun(&mut t, 1, [2; 16]);
        let hears = |t: &Table, a: usize, b: usize| t.rooms.rooms[&code].hears(t.seat(a), t.seat(b), t.now);
        assert_eq!([(1, 2), (2, 1), (0, 1), (0, 2), (2, 0)].map(|(a, b)| hears(&t, a, b)), [false, false, true, true, true]);
        (0..3).for_each(|i| drop(lines(&t, i)));
        t.say(2, ToServer::Say(Say::Phrase(0))).unwrap();
        t.say(1, ToServer::Say(Say::Phrase(1))).unwrap();
        assert_eq!([0, 1, 2].map(|i| lines(&t, i).len()), [2, 1, 1]);
        // Others can't put anybody out with it, but the host can keep them from coming in.
        t.say(2, ToServer::Leave).unwrap();
        let again = t.enter("Else", join(&code, "")).unwrap();
        key(&mut t, again, [2; 16]);
        assert_eq!(t.room().players.len(), 3);
        t.say(again, ToServer::Leave).unwrap();
        shun(&mut t, 0, [2; 16]);
        let again = t.enter("Else", join(&code, "")).unwrap();
        key(&mut t, again, [2; 16]);
        assert_eq!(t.room().players.len(), 2);
        while let crate::outbox::Next::Send(_) = t.seats[again].1.next(Instant::now()) {}
        assert_eq!(t.seats[again].1.next(Instant::now()), crate::outbox::Next::SendAndClose(protocol::encode(&protocol::ToClient::Closed(Refusal::NoEntry))));
        let friend = t.seat(1).token;
        assert!(t.rooms.way(&code, &friend, [2; 16], t.now).unwrap().pass.is_none(), "guests only pass on the code");

        // It holds whatever the host chooses.
        let mut t = Table::new(3);
        t.rooms.rooms.values_mut().next().unwrap().seats[1].shunned = vec![2];
        t.start();
        for hear in [Hear::Natural, Hear::Nearby] {
            t.say(0, ToServer::Hear(hear)).unwrap();
            let party = t.rooms.rooms.values().next().unwrap();
            let hears = [(1, 2), (2, 1), (0, 1), (2, 0)].map(|(a, b)| party.hears(&party.seats[a], &party.seats[b], t.now));
            assert_eq!(hears, [false, false, true, true], "{hear:?}");
        }
    }

    #[test]
    fn the_police_have_a_radio_and_hear_the_robber_from_everywhere() {
        let mut t = Table::new(4);
        let setup = Setup { mode: Mode::Getaway, ..t.room().setup };
        t.say(0, ToServer::Setup(setup)).unwrap();
        t.say(0, ToServer::Hear(Hear::Nearby)).unwrap();
        t.start();
        let id = t.room().heist.unwrap().robber;
        let robber = t.party().seats.iter().position(|s| s.id == id).unwrap();
        let [a, b, c] = std::array::from_fn(|i| (0..4).filter(|s| *s != robber).nth(i).unwrap());
        let place = |t: &mut Table, who: usize, s: i32| {
            let seat = &mut t.rooms.rooms.values_mut().next().unwrap().seats[who];
            seat.last.body = Body::Driving(Car { s, ..Car::default() });
        };
        let hears = |t: &Table, l: usize, s: usize| t.party().hears(&t.party().seats[l], &t.party().seats[s], t.now);
        [a, b, c].into_iter().zip([0, 1000_00, 2000_00]).for_each(|(who, s)| place(&mut t, who, s));
        // Whether the robber is beside one of them or far from all makes no difference to them.
        for (s, near) in [(3000_00, false), (100_00, true)] {
            place(&mut t, robber, s);
            assert!([(a, b), (c, a), (a, robber), (b, robber), (c, robber)].iter().all(|&(l, s)| hears(&t, l, s)));
            assert_eq!([hears(&t, robber, a), hears(&t, robber, c)], [near, false], "the robber hears those nearby");
        }
        // Whoever only watches isn't one of the police.
        t.rooms.rooms.values_mut().next().unwrap().seats[b].playing = false;
        assert!(!hears(&t, b, robber) && !hears(&t, b, a) && !hears(&t, a, b));
        t.rooms.rooms.values_mut().next().unwrap().seats[a].shunned = vec![id];
        assert!(!hears(&t, a, robber) && !hears(&t, robber, a) && hears(&t, c, robber));
        t.say(0, ToServer::Hear(Hear::Off)).unwrap();
        assert!(!hears(&t, a, c) && !hears(&t, c, robber));
    }

    #[test]
    fn whoever_was_removed_stays_out_for_a_while() {
        let mut t = Table::new(4);
        let code = t.room().code;
        let key = |t: &mut Table, seat: usize, who: Who| {
            let token = t.seat(seat).token;
            t.rooms.recognize(&code, &token, who, t.now);
        };
        key(&mut t, 1, [1; 16]);
        t.say(0, ToServer::Remove(1)).unwrap();
        assert_eq!(t.room().players.iter().map(|p| p.id).collect::<Vec<_>>(), [0, 2, 3]);
        while let crate::outbox::Next::Send(_) = t.seats[1].1.next(Instant::now()) {}
        assert_eq!(t.seats[1].1.next(Instant::now()), crate::outbox::Next::SendAndClose(protocol::encode(&protocol::ToClient::Closed(Refusal::LetGo))));
        assert_eq!(t.say(1, ToServer::Ready(true)), Err(Refusal::Expired));
        // Not from there, and not with that key from elsewhere.
        t.from = Some(1);
        assert_eq!(t.enter("Else", join(&code, "")), Err(Refusal::NoEntry));
        t.from = Some(9);
        let again = t.enter("Else", join(&code, "")).unwrap();
        key(&mut t, again, [1; 16]);
        assert_eq!(t.room().players.len(), 3);
        // Somebody in the same house as others takes only themselves out.
        let (a, b) = (t.enter("A", join(&code, "")).unwrap(), t.seats.len());
        key(&mut t, a, [2; 16]);
        t.say(3, ToServer::Leave).unwrap();
        t.enter("B", join(&code, "")).unwrap();
        t.say(0, ToServer::Remove(t.seats[a].0.player)).unwrap();
        t.say(b, ToServer::Leave).unwrap();
        t.enter("B", join(&code, "")).unwrap();
        // An invitation from the host is good again, and so is everybody after half an hour.
        let host = t.seat(0).token;
        let pass = t.rooms.way(&code, &host, [1; 16], t.now).unwrap().pass.unwrap();
        t.enter("Else", Enter::Invited { code: code.clone(), pass }).unwrap();
        t.say(2, ToServer::Leave).unwrap();
        t.now += BARRED;
        let late = t.enter("A", join(&code, "")).unwrap();
        key(&mut t, late, [2; 16]);
        assert_eq!(t.room().players.len(), 4);
        // Nobody removes themselves, and the next host can do the same.
        let next = t.seats[late].0.player;
        for message in [ToServer::Remove(0), ToServer::MakeHost(99)] {
            t.say(0, message).unwrap();
            assert_eq!(t.notice(0), Some(Notice::NotNow));
        }
        t.say(0, ToServer::MakeHost(next)).unwrap();
        t.say(late, ToServer::Remove(0)).unwrap();
        assert_eq!((t.rooms.rooms[&code].host, t.rooms.rooms[&code].seats.len()), (next, 3));

        // The second one from the same house takes the others there out as well, unless they are in already.
        let mut t = Table::new(1);
        let code = t.room().code;
        t.from = Some(9);
        let stays = t.enter("B", join(&code, "")).unwrap();
        for i in 1..3 {
            let who = t.enter("A", join(&code, "")).unwrap();
            let token = t.seat(who).token;
            t.rooms.recognize(&code, &token, [i; 16], t.now);
            t.say(0, ToServer::Remove(t.seats[who].0.player)).unwrap();
        }
        assert_eq!(t.enter("A", join(&code, "")), Err(Refusal::NoEntry));
        let back = Enter::Resume { code: code.clone(), token: t.seat(stays).token };
        t.enter("B", back).unwrap();
        let host = t.seat(0).token;
        let pass = t.rooms.way(&code, &host, [2; 16], t.now).unwrap().pass.unwrap();
        t.enter("A", Enter::Invited { code, pass }).unwrap();
        assert_eq!(t.room().players.len(), 3);
    }

    /// A lobby of the server's own with bots, and those who drive them.
    fn with_bots(mode: Mode, road: u8, bots: Bots, config: Config) -> (Table, crate::bots::Crew, std::sync::mpsc::Receiver<Hired>, String) {
        let (send, hired) = std::sync::mpsc::channel();
        let preset = Preset { name: "Bots".into(), password: Password::default(), mode, road, density: 1, damage: 1, weather: 0, contact: mode == Mode::Race || road == sim::Road::PuttPalace.index(), balls: true, carts: true, aim_line: true, evening: Default::default(), hear: Hear::Natural, seats: 4, bots };
        let mut t = Table::new(0);
        t.rooms = Rooms::new(Config { lobbies: vec![preset], ..config }).with_crew(send);
        let code = t.rooms.list().lobbies[0].code.clone();
        (t, crate::bots::Crew::default(), hired, code)
    }

    /// The holes of the putting course have ends of their own, so this has to hold there as well.
    #[test]
    fn nobody_waits_for_bots_that_play_mini_golf_alone() {
        let (mut t, _, _hired, code) = with_bots(Mode::Golf, sim::Road::PuttPalace.index(), Bots { count: 2, skill: Skill::Normal }, Config::default());
        t.enter("A", join(&code, "")).unwrap();
        t.say(0, ToServer::Ready(true)).unwrap();
        t.wait(20.0);
        assert!(t.party().green.is_some());
        let late = t.enter("B", join(&code, "")).unwrap();
        t.say(0, ToServer::Leave).unwrap();
        t.wait(0.5);
        assert!(t.party().phase == Phase::Lobby && !t.seat(late).playing);
    }

    #[test]
    fn wins_are_kept_once_for_whoever_goes() {
        let mut t = Table::new(4);
        let code = t.room().code;
        let known = |t: &mut Table, who: usize, id: u8| {
            let token = t.seat(who).token;
            t.rooms.recognize(&code, &token, [id; 16], t.now);
        };
        (1..4).for_each(|who| known(&mut t, who, who as u8));
        t.rooms.rooms.values_mut().next().unwrap().seats.iter_mut().for_each(|s| s.wins = 1 + s.id);
        // One leaves in the lobby, and two lose the line in the match. The first of those is back at once, but in another seat.
        t.say(3, ToServer::Leave).unwrap();
        t.seats.truncate(3);
        t.start();
        for who in [1, 2] {
            let key = t.seats[who].0.clone();
            t.rooms.disconnected(t.now, &key);
        }
        let back = t.enter("P1", join(&code, "")).unwrap();
        known(&mut t, back, 1);
        t.wait(30.0);
        assert_eq!(t.seat(back).wins, 2);
        assert_eq!(t.party().wins, [([3; 16], 4), ([2; 16], 3)]);
    }

    /// Whole matches in no time, with one person who never moves. What the bots say has to
    /// pass the same checks as anybody's, without a single doubt.
    #[test]
    fn bots_play_to_the_end_and_never_look_like_cheats() {
        // `gap`: so many steps go by before anything of what they do gets through.
        let play = |mode: Mode, road: u8, skill: Skill, gap: u32| {
            let (mut t, mut crew, hired, code) = with_bots(mode, road, Bots { count: 2, skill }, Config::default());
            let waiting = std::cell::RefCell::new(HashMap::<u8, (u32, Play)>::new());
            t.enter("A", join(&code, "")).unwrap();
            t.say(0, ToServer::Ready(true)).unwrap();
            let dirt = road == sim::Road::DivotDowns.index();
            let (mut done, mut ways) = (Vec::new(), [0; 2]);
            for _ in 0..60 * 620 {
                t.now += SECOND / 60;
                t.rooms.tick(t.now);
                hired.try_iter().for_each(|h| crew.hire(h));
                if dirt {
                    // One that likes the way through the middle, and one that doesn't.
                    let seats = &mut t.rooms.rooms.get_mut(&code).unwrap().seats;
                    seats.iter_mut().filter(|s| s.bot.is_some()).zip([CarKind::DirtBike, CarKind::Coupe]).for_each(|(s, car)| s.car = car);
                }
                let rooms = std::cell::RefCell::new(&mut t.rooms);
                let now = t.now;
                let said = std::cell::RefCell::new(Vec::new());
                let send = |key: &Key, mut message: ToServer| {
                    if let ToServer::Play(play) = &mut message
                        && let Some(tick) = play.state.map(|s| s.tick).filter(|_| gap > 0)
                    {
                        let mut waiting = waiting.borrow_mut();
                        let (last, old) = waiting.entry(key.player).or_default();
                        old.shoves.append(&mut play.shoves);
                        old.ball = play.ball.or(old.ball);
                        if tick < *last + gap {
                            return Ok(());
                        }
                        (*last, play.shoves, play.ball) = (tick, std::mem::take(&mut old.shoves), old.ball.take());
                    }
                    if let ToServer::Play(Play { state: Some(state), .. }) = &message {
                        said.borrow_mut().push((key.player, state.run));
                    }
                    rooms.borrow_mut().receive(now, key, message)
                };
                crew.work(now, send, |key| panic!("{key:?} gave up"));
                let party = &t.rooms.rooms[&code];
                let bots = || party.seats.iter().filter(|s| s.bot.is_some());
                let only = sim::Road::from_index(road).only();
                assert!(party.seats.iter().all(|s| !s.playing || only.is_none_or(|car| s.playing_in == car)));
                // What they really made in Cut Up is never taken for too much.
                for (id, run) in said.into_inner() {
                    let known = party.seats.iter().find(|s| s.id == id).unwrap().last.run;
                    assert!(known.number != run.number || known.points >= run.points || !matches!(party.phase, Phase::Playing { .. }), "{run:?}, but {known:?}");
                }
                assert!(bots().all(|s| s.strikes == 0), "{mode:?} on {road}: {:?}", bots().map(|s| (s.strikes, s.last, s.ball)).collect::<Vec<_>>());
                bots().filter(|s| dirt && s.playing).for_each(|s| ways[sim::dirt::short(s.position() as f32 / 100.0).is_some() as usize] += 1);
                // Nothing they finish is missing on the boards.
                assert!(bots().all(|s| s.counts || road == sim::Road::CutUp.index() || !s.result.is_some_and(|r| r.holed)));
                if party.matches == 1 && bots().all(|s| s.result.is_some()) {
                    done = bots().map(|s| s.result.unwrap()).collect();
                    break;
                }
                // There it is over for everybody at once.
                if let Some(card) = &party.card {
                    done = card.players.iter().filter(|p| p.bot).map(|p| p.result.unwrap()).collect();
                    break;
                }
            }
            assert_eq!(done.len(), 2, "{mode:?} on {road} never ended");
            // Once through the middle is just short of 20 seconds, and in some races they do no more of it than that.
            assert!(!dirt || ways.iter().all(|w| *w > 60 * 15), "{ways:?}");
            let cut_up = road == sim::Road::CutUp.index();
            println!("{mode:?} {road} {skill:?}: {:?}", done.iter().map(|r| (r.holed, r.total(sim::Road::from_index(road)) as i32)).collect::<Vec<_>>());
            assert!(done.iter().any(|r| r.holed && r.won.is_none() && (cut_up || r.finish.helped)), "{mode:?} on {road}: {done:?}");
        };
        // One course each is enough for the checks. ALL=1 after changes to the bots.
        let all = std::env::var("ALL").is_ok();
        std::thread::scope(|scope| {
            for gap in [0, 3 * TICK_RATE] {
                scope.spawn(move || play(Mode::Race, sim::Road::CutUp.index(), Skill::Normal, gap));
            }
            // Three laps in one place, where whoever is ahead comes up from behind, and two ways round.
            for gap in [0, 3 * TICK_RATE] {
                scope.spawn(move || play(Mode::Race, sim::Road::DivotDowns.index(), Skill::Hard, gap));
            }
            // Two laps over a hill, which everybody rides on the dirt bike.
            scope.spawn(move || play(Mode::Race, sim::Road::BunkerHill.index(), Skill::Hard, 0));
            for road in sim::Road::ALL.map(sim::Road::index) {
                let skill = Skill::ALL[road as usize % 3];
                if all || road == 1 {
                    scope.spawn(move || play(Mode::Race, road, skill, 0));
                }
                if all || road == 0 {
                    scope.spawn(move || play(Mode::Golf, road, skill, 0));
                }
            }
        });
    }

    /// Whoever jumps off a bike that is going fast finds it lying there, also up on the hill, and gets back on.
    #[test]
    fn a_bike_that_fell_over_on_a_hill_can_be_ridden_on() {
        let (mut t, mut crew, hired, code) = with_bots(Mode::Race, sim::Road::BunkerHill.index(), Bots { count: 3, skill: Skill::Hard }, Config::default());
        t.enter("A", join(&code, "")).unwrap();
        t.say(0, ToServer::Ready(true)).unwrap();
        crate::bots::JUMPS_OFF.set(13 * TICK_RATE);
        let (mut off, mut waits, mut longest) = (0, HashMap::<u8, u32>::new(), 0);
        for _ in 0..60 * 150 {
            step(&mut t, &mut crew, &hired);
            let party = &t.rooms.rooms[&code];
            assert!(party.seats.iter().all(|s| s.strikes == 0), "{:?}", party.seats.iter().map(|s| (s.strikes, s.last)).collect::<Vec<_>>());
            for s in party.seats.iter().filter(|s| s.bot.is_some() && s.playing) {
                let wait = waits.entry(s.id).or_default();
                if matches!(s.last.body, Body::OnFoot(_)) {
                    off += u32::from(*wait == 0);
                    *wait += 1;
                    longest = longest.max(*wait);
                    assert!(*wait < 60 * 15, "{:?} at {:?}", s.last, party.traffic.as_ref().unwrap().place(s.ride));
                } else {
                    *wait = 0;
                }
            }
        }
        println!("{off} times off, at most {} s", longest as f32 / 60.0);
        assert!(off > 15, "{off}");
    }

    /// What a round of Getaway came to.
    #[derive(Debug)]
    struct Chased {
        car: CarKind,
        seconds: f32,
        bags: u8,
        ending: sim::chase::Ending,
        points: [u16; sim::PLAYERS],
        strikes: u32,
        swapped: bool,
        spiked: bool,
    }

    /// A match of Getaway between bots only, on a road, with so many players.
    fn chase_with_bots(road: u8, players: u8, skill: Skill, density: u8, car: Option<CarKind>, trace: bool) -> Vec<Chased> {
        let (mut t, mut crew, hired, code) = with_bots(Mode::Getaway, road, Bots { count: players - 1, skill }, Config::default());
        t.rooms.rooms.get_mut(&code).unwrap().setup.density = density;
        t.enter("A", join(&code, "")).unwrap();
        let actor = random::<1>()[0] as usize % bots::CAST.len();
        crew.hire(Hired { key: t.seats[0].0.clone(), outbox: t.seats[0].1.clone(), who: actor, skill });
        t.rooms.rooms.get_mut(&code).unwrap().seats[0].car = bots::CAST[actor].car;
        t.say(0, ToServer::Ready(true)).unwrap();
        let (mut all, mut seen, mut spiked, mut doubts) = (Vec::new(), None, false, 0);
        for frame in 0..60 * 60 * 20 {
            t.now += SECOND / 60;
            t.rooms.tick(t.now);
            hired.try_iter().for_each(|h| crew.hire(h));
            if let Some(car) = car {
                t.rooms.rooms.get_mut(&code).unwrap().seats.iter_mut().for_each(|s| s.car = car);
            }
            let rooms = std::cell::RefCell::new(&mut t.rooms);
            crew.work(t.now, |key, message| rooms.borrow_mut().receive(t.now, key, message), |key| panic!("{key:?} gave up"));
            let party = &t.rooms.rooms[&code];
            if trace && frame % 60 == 0 && let Some((c, tick)) = party.watch() && tick >= GO_TICK {
                print!("{:5.1} bar {:.2} bags {} {} unk {} van {:?} sp {:?}", (tick - GO_TICK) as f32 / 240.0, c.bar, c.bags, if c.in_sight { "seen" } else { "    " }, c.unknown > tick, c.van, c.spikes.map(|s| (s.s as i32, s.used)));
                let mut seats: Vec<_> = party.seats.iter().filter(|s| s.playing).collect();
                seats.sort_by_key(|s| s.slot);
                for s in seats {
                    match s.last.body {
                        Body::Driving(c) => print!(" | {:5} {:4} {:4}{}{}", c.s / 100, c.x / 100, (c.speed as f32 / 100.0 * (c.yaw as f32 / 1000.0).cos()) as i32, if c.flags & CRASHED != 0 { "X" } else { "" }, if s.last.damage.0.is_stuck() { "D" } else { "" }),
                        b => print!(" | {:5} {:?}", s.position() / 100, if let Body::OnFoot(f) = b { f.act } else { Act::Free }),
                    }
                }
                println!(" {:?}", c.points);
            }
            if let Some((c, tick)) = party.watch() {
                spiked = c.spikes.is_some_and(|s| s.used) || spiked && tick > GO_TICK;
            }
            let strikes = party.seats.iter().map(|s| s.strikes).sum();
            if strikes > doubts {
                println!("strike: {:?}", party.seats.iter().filter(|s| s.strikes > 0).map(|s| (s.slot, s.ride, s.last, s.claimed)).collect::<Vec<_>>());
            }
            doubts = strikes;
            if let Some((heist, ending, chase)) = party.verdict() {
                if seen != Some(heist.round) {
                    seen = Some(heist.round);
                    let Phase::Playing { start, .. } = party.phase else { panic!() };
                    let robber = party.seats.iter().find(|s| s.id == heist.robber).unwrap();
                    let seconds = tick_at(start, t.now).saturating_sub(GO_TICK) as f32 / 240.0;
                    all.push(Chased { car: robber.playing_in, seconds, bags: chase.bags, ending, points: chase.points, strikes: party.seats.iter().map(|s| s.strikes).sum(), swapped: chase.unknown > 0, spiked });
                    if trace {
                        println!("{:?}", all.last().unwrap());
                    }
                }
            } else if party.card.is_some() {
                return all;
            }
        }
        panic!("it never ended: {all:?}");
    }

    /// How often who wins. `ROAD`, `PLAYERS`, `SKILL`, `DENSITY` and `KIND` pick what to play, `RUNS` how often,
    /// and `TRACE=1` shows one match second by second.
    #[test]
    #[ignore = "takes a while"]
    fn chases() {
        let get = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<usize>().ok());
        let trace = get("TRACE").is_some();
        let runs = if trace { 1 } else { get("RUNS").unwrap_or(5) };
        let mut jobs = Vec::new();
        for road in get("ROAD").map_or(sim::Road::CHASES.map(|r| r.index().into()).to_vec(), |r| vec![r]) {
            for _ in 0..runs {
                jobs.push(road as u8);
            }
        }
        let (next, done) = (std::sync::atomic::AtomicUsize::new(0), std::sync::Mutex::new(Vec::new()));
        std::thread::scope(|scope| {
            for _ in 0..if trace { 1 } else { get("THREADS").unwrap_or(8) } {
                scope.spawn(|| {
                    while let Some(&road) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let skill = Skill::ALL[get("SKILL").unwrap_or(1)];
                        let kind = get("KIND").map(|k| CarKind::EVERY[k]);
                        let all = chase_with_bots(road, get("PLAYERS").unwrap_or(4) as u8, skill, get("DENSITY").unwrap_or(1) as u8, kind, trace);
                        done.lock().unwrap().extend(all.into_iter().map(|c| (road, c)));
                    }
                });
            }
        });
        let done = done.into_inner().unwrap();
        let line = |name: String, of: Vec<&Chased>| {
            use sim::chase::Ending::*;
            let n = of.len().max(1) as f32;
            let share = |e| of.iter().filter(|c| c.ending == e).count() as f32 / n * 100.0;
            let mean = |f: &dyn Fn(&Chased) -> f32| of.iter().map(|c| f(c)).sum::<f32>() / n;
            println!("{name:18} {:3} rounds: busted {:3.0}%, van {:3.0}%, time {:3.0}%, {:4.0} s, {:.1} bags, robber {:4.0}, police {:4.0} {:4.0} {:4.0}, swapped {:.0}%, spiked {:.0}%, strikes {}",
                of.len(), share(Busted), share(Away), share(Outlasted), mean(&|c| c.seconds), mean(&|c| c.bags.into()),
                mean(&|c| c.points[0].into()), mean(&|c| c.points[1].into()), mean(&|c| c.points[2].into()), mean(&|c| c.points[3].into()),
                mean(&|c| f32::from(c.swapped)) * 100.0, mean(&|c| f32::from(c.spiked)) * 100.0,
                of.iter().map(|c| c.strikes).sum::<u32>());
        };
        for road in sim::Road::CHASES.map(sim::Road::index) {
            let of: Vec<_> = done.iter().filter(|d| d.0 == road).map(|d| &d.1).collect();
            if !of.is_empty() {
                line(sim::Road::from_index(road).name().into(), of);
            }
        }
        for car in CarKind::EVERY {
            let of: Vec<_> = done.iter().filter(|d| d.1.car == car).map(|d| &d.1).collect();
            if !of.is_empty() {
                line(format!("{car:?}"), of);
            }
        }
        line("all".into(), done.iter().map(|d| &d.1).collect());
    }

    /// Whoever is caught would like to be somewhere else, or not to have heard of it.
    #[test]
    fn nobody_talks_their_way_out_of_a_bust() {
        let mut t = Table::new(2);
        let setup = Setup { mode: Mode::Getaway, ..t.room().setup };
        t.say(0, ToServer::Setup(setup)).unwrap();
        t.start();
        let Phase::Playing { start, .. } = t.room().phase else { panic!() };
        let robber = usize::from(t.room().players[1].id == t.room().heist.unwrap().robber);
        let (police, van) = (1 - robber, 1500_00);
        let go = |t: &mut Table, tick: u32| {
            t.now = start + (u64::from(tick) * SECOND).div_ceil(u64::from(TICK_RATE));
            t.rooms.tick(t.now);
        };
        let stand = |t: &mut Table, who: usize, tick: u32, s: i32| {
            let Body::Driving(car) = t.last(who).body else { panic!() };
            t.say(who, play(State { tick, body: Body::Driving(Car { s, speed: 0, ..car }), ..t.last(who) })).unwrap();
        };
        let (mine, theirs) = (t.last(robber).position(), t.last(police).position());
        let mut tick = GO_TICK;
        while tick < GO_TICK + sim::chase::SPIKES_AT {
            tick += 60;
            go(&mut t, tick);
            stand(&mut t, robber, tick, mine);
            stand(&mut t, police, tick, theirs);
        }
        // Spikes are not for robbers.
        t.say(robber, ToServer::Spikes).unwrap();
        assert!(t.party().watch().unwrap().0.can_spike);
        // The robber claims to be at a van far away, and says nothing any more after that.
        for i in 0..200 {
            tick += 12;
            go(&mut t, tick);
            stand(&mut t, police, tick, theirs + (i * 100).min(mine - theirs - 6_00));
            if i < 3 {
                stand(&mut t, robber, tick, van);
            }
            if t.party().verdict().is_some() {
                break;
            }
        }
        let (_, ending, chase) = t.party().verdict().expect("they stood right beside each other");
        assert_eq!(ending, sim::chase::Ending::Busted);
        assert!(t.last(robber).position() == mine && chase.points[1] > 100 && chase.points[0] < 30, "{chase:?}");
    }

    /// One round goes straight into the next one, whose clock starts anew.
    #[test]
    fn nothing_is_left_of_a_round_once_the_next_one_has_begun() {
        let mut t = Table::new(3);
        let setup = Setup { mode: Mode::Getaway, ..t.room().setup };
        t.say(0, ToServer::Setup(setup)).unwrap();
        t.start();
        let Phase::Playing { number, start, .. } = t.room().phase else { panic!() };
        t.now = start + 40 * SECOND;
        t.rooms.tick(t.now);
        let old = State { tick: tick_at(start, t.now), ..t.last(0) };
        t.say(0, play(old)).unwrap();
        assert_eq!(t.last(0), old);
        t.seats[1].1.moves(&[(3, old.tick, protocol::Now::Driven)]);
        let party = t.rooms.rooms.values_mut().next().unwrap();
        assert!(party.set_off(t.now));
        party.announce();
        let told = drain(&t, 1);
        assert!(matches!(told.last(), Some(protocol::ToClient::Room(r)) if matches!(r.phase, Phase::Playing { number: n, .. } if n == number + 1)), "{told:?}");
        // Whoever hasn't heard of it yet goes on with the old one, and that is no cheating. If their line was stuck
        // meanwhile, all of it comes at once and seconds later.
        t.wait(3.0);
        for i in 0..78 {
            t.say(0, play(State { tick: old.tick + 4 * i, ..old })).unwrap();
        }
        assert_eq!((t.seat(0).strikes, t.last(0).tick), (0, 0));
        // But not any more once they have said something about the new one.
        let Phase::Playing { start, .. } = t.room().phase else { panic!() };
        let new = State { tick: tick_at(start, t.now), ..t.last(0) };
        t.say(0, play(new)).unwrap();
        t.say(0, play(old)).unwrap();
        assert_eq!((t.seat(0).strikes, t.last(0)), (1, new));
    }

    /// The police get points for being near, so those must not tell which car the robber hides in.
    #[test]
    fn points_do_not_tell_where_the_robber_hides() {
        let mut t = Table::new(2);
        let setup = Setup { mode: Mode::Getaway, ..t.room().setup };
        t.say(0, ToServer::Setup(setup)).unwrap();
        t.start();
        let Phase::Playing { start, .. } = t.room().phase else { panic!() };
        let robber = usize::from(t.room().players[1].id == t.room().heist.unwrap().robber);
        let police = 1 - robber;
        let (mine, theirs) = (t.last(robber).position(), t.last(police).position());
        let (mut hid, mut seen) = (0, 0);
        for i in 0..400 {
            let tick = GO_TICK + 60 + i * 12;
            t.now = start + (u64::from(tick) * SECOND).div_ceil(u64::from(TICK_RATE));
            t.rooms.tick(t.now);
            if i == 10 {
                // Another car, with nobody near enough to see it.
                let seat = t.rooms.rooms.values_mut().next().unwrap().seats.iter_mut().find(|s| s.slot == 0).unwrap();
                seat.ride += 9;
                seat.last.ride = seat.ride;
            }
            for (who, s) in [(robber, mine), (police, (theirs + i as i32 * 100).min(mine - 30_00).max(theirs))] {
                let Body::Driving(car) = t.last(who).body else { panic!() };
                t.say(who, play(State { tick, body: Body::Driving(Car { s, speed: 0, ..car }), ..t.last(who) })).unwrap();
            }
            let (chase, told) = (t.party().watch().unwrap().0, t.party().chase_so_far().unwrap());
            if chase.in_sight {
                assert_eq!(told.points, chase.points);
                seen = told.points[1];
            } else {
                assert_eq!((told.points[1], told.points[0]), (0, chase.points[0]));
                hid = chase.points[1];
            }
        }
        assert!(hid > 3 && seen > hid, "{hid} while they hid, {seen} after that");
    }

    /// In Cut Up the best run wins, so points and places are what anybody would lie about.
    #[test]
    fn nobody_makes_up_points_or_jumps_ahead_in_cut_up() {
        let mut t = Table::new(2);
        let setup = Setup { road: sim::Road::CutUp.index(), ..t.room().setup };
        t.say(0, ToServer::Setup(setup)).unwrap();
        t.start();
        let Phase::Playing { start, deadline: Some(end), .. } = t.room().phase else { panic!() };
        assert_eq!(end, GO_TICK + protocol::CUT_UP);
        let go = |t: &mut Table, tick: u32, s: i32, run: (u8, u32)| {
            t.now = start + (u64::from(tick) * SECOND).div_ceil(u64::from(TICK_RATE));
            t.rooms.tick(t.now);
            let Body::Driving(car) = t.last(0).body else { panic!() };
            let run = protocol::Run { number: run.0, points: run.1 };
            let state = State { tick, run, body: Body::Driving(Car { s, ..car }), ..t.last(0) };
            t.say(0, play(state)).unwrap();
            (t.last(0).run.points, t.last(0).position(), t.seat(0).strikes)
        };
        let from = 500_00;
        let rolled = t.last(0).position() as f32 / 100.0 + 500.0;
        go(&mut t, GO_TICK - 24, from - 5_00, (0, 0));
        for i in 0..20 {
            go(&mut t, GO_TICK + 12 * i, from + 2_50 * i as i32, (0, 0));
        }
        let (points, s, strikes) = go(&mut t, GO_TICK + 240, from + 50_00, (0, 1_000_000));
        assert!(points < 5_000 && s == from + 50_00 && strikes == 0, "{points} at {s}, {strikes}");
        // Neither on the way nor with another run.
        assert_eq!(go(&mut t, GO_TICK + 252, from + 900_00, (0, 0)).1, s);
        assert_eq!(go(&mut t, GO_TICK + 480, from + 900_00, (1, 0)), (points, s, 2));
        // Beside a friend, or where the last one ended.
        assert_eq!(go(&mut t, GO_TICK + 492, from + 60_00, (1, 0)), (0, from + 60_00, 2));
        assert!(t.room().players[0].best == points);

        // Sliding round and round, and in and out beside somebody, is worth no more than anything else.
        let mut t = Table::new(2);
        t.say(0, ToServer::Setup(setup)).unwrap();
        t.start();
        let Phase::Playing { start, .. } = t.room().phase else { panic!() };
        let drive = |t: &mut Table, tick: u32, x: f32, s: f32| {
            t.now = start + (u64::from(tick) * SECOND).div_ceil(u64::from(TICK_RATE));
            t.rooms.tick(t.now);
            let car = Car { x: (x * 100.0) as i16, s: (s * 100.0) as i32, speed: 60_00, drift: i16::MAX, ..Car::default() };
            t.say(0, play(State { tick, run: protocol::Run { number: 0, points: 1_000_000 }, body: Body::Driving(car), ..t.last(0) })).unwrap();
            let points = t.last(0).run.points;
            assert!(t.last(0).tick == tick && t.seat(0).strikes == 0, "{s} at {tick}");
            assert!(points <= 5_000 + 40 * (tick - GO_TICK), "{points}");
        };
        // The first they say is after a second of loading, and by then they have rolled up to the start.
        let mut tick = GO_TICK + TICK_RATE;
        let mut s = rolled + 60.0;
        drive(&mut t, tick, 0.0, s);
        let seen = |t: &Table| {
            let around = t.seat(0).around.as_ref().unwrap();
            (0u16..).take_while(|v| around.kind(*v).is_some()).filter_map(|v| Some((v, around.place(v).map(|b| sim::Body { s: b.s + around.base(), ..b })?))).collect::<Vec<_>>()
        };
        let beside = seen(&t).into_iter().filter(|v| v.1.vs > 0.0 && v.1.s > s + 20.0).min_by(|a, b| a.1.s.total_cmp(&b.1.s)).unwrap().0;
        for i in 0..2400 {
            tick += 2;
            let b = seen(&t).into_iter().find(|v| v.0 == beside).unwrap().1;
            let edge = b.s + if i % 2 == 0 { 0.4 } else { -0.4 };
            s = edge.min(s + 0.5);
            drive(&mut t, tick, b.x, s);
        }
        assert!(s > rolled + 100.0);
    }

    #[test]
    fn nobody_sends_a_way_to_stand_that_there_is_not() {
        let mut t = Table::new(1);
        let wild = Look(vec![7; 9], protocol::Dyes::default(), protocol::Tune { height: 255, camber: 3, tires: 200 });
        // The first car here can't be lifted.
        let most = protocol::Tune { height: 0, camber: 2, tires: 0 };
        let code = t.seats[0].0.code.clone();
        let hello = Hello { name: "Low".into(), car: 0, look: wild.clone(), password: t.password.clone(), enter: join(&code, "") };
        t.rooms.enter(t.now, IpAddr::from([10, 0, 0, 9]), hello, true, Arc::new(Outbox::default())).unwrap();
        t.say(0, ToServer::Look(wild)).unwrap();
        assert!(t.room().players.iter().all(|p| p.look == Look(vec![7; 9], protocol::Dyes::default(), most)));
        // The second one can, and nobody has to say again how it stands.
        t.say(0, ToServer::Car(sim::CarKind::Pickup.index())).unwrap();
        let heights: Vec<u8> = t.room().players.iter().map(|p| p.look.2.height).collect();
        assert_eq!(heights, [protocol::Tune::LIFTED, 0]);
    }

    #[test]
    fn people_come_and_go_at_a_meet_until_the_host_closes_it() {
        let mut t = Table::new(1);
        t.wait(10.0);
        let setup = Setup { road: sim::Road::CarMeet.index(), ..t.room().setup };
        t.say(0, ToServer::Setup(setup)).unwrap();
        // The first one waits there for the others. A punch in the last match was long after the start of this one.
        t.rooms.rooms.values_mut().next().unwrap().seats[0].punched = 144_000;
        t.start();
        assert_eq!(t.seat(0).punched, 0);
        let Phase::Playing { start, .. } = t.room().phase else { panic!() };
        assert!(tick_at(start, t.now) >= GO_TICK, "they don't wait for a countdown");
        // Longer than any match may take, with a sign of life now and then.
        for _ in 0..4 {
            t.wait(925.0);
            t.say(0, ToServer::Look(Look::default())).unwrap();
        }
        let code = t.seats[0].0.code.clone();
        for i in 1..4 {
            assert_eq!(t.enter(&format!("P{i}"), join(&code, "")).unwrap(), i);
            t.wait(0.5);
            assert!(t.seat(i).playing && usize::from(t.seat(i).slot) == i);
            // At once somewhere in the lot, without anybody having to believe a leap.
            let Phase::Playing { start, .. } = t.room().phase else { panic!() };
            let last = t.last(i);
            t.say(i, play(State { tick: tick_at(start, t.now), ..last })).unwrap();
            assert!(t.last(i).tick > last.tick && t.seat(i).strikes == 0);
        }
        // They hear the same songs, and nobody hears one that somebody asked for who has left.
        let on = t.room().dj.unwrap().now.song;
        let song = |n: u8| (on + n) % protocol::dj::SONGS.len() as u8;
        t.say(1, ToServer::Song(song(1))).unwrap();
        t.say(2, ToServer::Song(song(2))).unwrap();
        t.say(3, ToServer::Song(song(2))).unwrap();
        assert_eq!(t.room().dj.unwrap().next.iter().map(|w| w.song).collect::<Vec<_>>(), [song(1), song(2)]);
        // He takes one tip at a time, and everybody hears who gave it. The other one is told that it wasn't taken.
        assert_eq!(t.notice(3), Some(Notice::NotNow));
        t.say(3, ToServer::Tip(protocol::dj::Favor::Stop)).unwrap();
        t.say(0, ToServer::Tip(protocol::dj::Favor::Play(song(3)))).unwrap();
        assert_eq!((t.notice(0), t.notice(3)), (Some(Notice::NoTip), None));
        let dj = t.room().dj.unwrap();
        assert!(dj.quiet && dj.tip.is_some_and(|tip| tip.player == t.seats[3].0.player) && dj.next.len() == 2);
        // It ends by itself, and the line goes on.
        t.wait(f64::from(protocol::dj::QUIET / TICK_RATE + 1));
        assert!(t.room().dj.is_some_and(|dj| !dj.quiet && dj.now.song == song(1) && dj.next.len() == 1));
        // Everybody can have another car there, in the middle of it.
        let car = if t.seat(2).car == CarKind::Bus { CarKind::Taxi } else { CarKind::Bus };
        t.say(2, ToServer::Car(car.index())).unwrap();
        assert!((t.seat(2).car, t.seat(2).driving) == (car, car));
        // Cars break there, and another one is whole. We may hear that before we hear of the other car.
        let hurt = protocol::Damage(sim::Damage::wreck(1));
        for damage in [hurt, protocol::Damage::default()] {
            t.wait(0.5);
            let Phase::Playing { start, .. } = t.room().phase else { panic!() };
            t.say(2, play(State { tick: tick_at(start, t.now), damage, ..t.last(2) })).unwrap();
            assert!(t.last(2).damage == damage && t.seat(2).strikes == 0);
        }
        t.say(1, ToServer::Leave).unwrap();
        t.wait(0.5);
        assert!(t.room().dj.is_some_and(|dj| dj.now.song == song(2) || dj.next.iter().all(|w| w.song == song(2))));
        let again = t.enter("Late", join(&code, "")).unwrap();
        t.wait(0.5);
        assert!(t.seat(again).slot == 1 && t.room().players.len() == 4);
        t.say(2, ToServer::CloseMeet).unwrap();
        assert!(matches!(t.room().phase, Phase::Playing { .. }));
        // As if one of them had got into the car of another one, who then leaves.
        let (thief, car) = (t.seats[3].0.player, t.seat(again).ride);
        t.rooms.rooms.values_mut().next().unwrap().seat(thief).unwrap().ride = car;
        t.say(again, ToServer::Leave).unwrap();
        t.say(2, ToServer::Leave).unwrap();
        let next = t.enter("Next", join(&code, "")).unwrap();
        t.wait(0.5);
        assert!(t.seat(next).playing && t.seat(next).slot == 2, "nobody gets a car that somebody drives");
        // Unless there is no other one: then both have it, as nobody can wait until the first one gets out.
        let last = t.enter("Last", join(&code, "")).unwrap();
        t.wait(0.5);
        assert!(t.seat(last).playing && t.seat(last).ride == car && t.seat(3).ride == car);
        // When one gets out the other drives on in it, and nothing is left standing.
        let stands = |t: &Table| t.party().traffic.as_ref().unwrap().place(car).is_some();
        let Phase::Playing { start, .. } = t.room().phase else { panic!() };
        let Body::Driving(at) = t.last(last).body else { panic!() };
        t.say(last, play(foot(&t.last(last), tick_at(start, t.now), at.x + 150, at.s, Act::Free))).unwrap();
        assert!(!t.seat(last).sits() && !stands(&t));
        t.say(last, ToServer::Leave).unwrap();
        // It stays there when the other one leaves as well.
        assert!(!stands(&t));
        t.say(3, ToServer::Leave).unwrap();
        assert!(stands(&t));
        let last = t.enter("Last", join(&code, "")).unwrap();
        t.wait(0.5);
        assert!(t.seat(last).playing && t.seat(last).slot == 1);
        t.say(0, ToServer::CloseMeet).unwrap();
        assert!(t.room().phase == Phase::Lobby && t.over().is_none() && t.room().dj.is_none());
    }

    #[test]
    fn friends_ride_along_at_a_meet_as_long_as_there_is_a_seat() {
        let mut t = Table::new(4);
        t.wait(10.0);
        let setup = Setup { road: sim::Road::CarMeet.index(), ..t.room().setup };
        t.say(0, ToServer::Setup(setup)).unwrap();
        t.say(0, ToServer::Car(CarKind::Coupe.index())).unwrap();
        (1..4).for_each(|who| t.say(who, ToServer::Ready(true)).unwrap());
        t.start();
        t.wait(0.5);
        let step = |t: &Table| {
            let Phase::Playing { start, .. } = t.room().phase else { panic!() };
            tick_at(start, t.now)
        };
        let (ride, Body::Driving(car)) = (t.last(0).ride, t.last(0).body) else { panic!() };
        // Everybody gets out, and goes to the car of the first one.
        for who in 1..4 {
            t.rooms.rooms.values_mut().next().unwrap().seats[who].last.body = Body::Driving(Car { x: car.x + 200, s: car.s, speed: 0, ..car });
            let out = foot(&t.last(who), step(&t), car.x + 200, car.s, Act::Free);
            t.say(who, play(out)).unwrap();
            assert!(!t.seat(who).sits());
        }
        let rides = |t: &mut Table, who: usize, s: i32| {
            t.wait(0.1);
            let state = foot(&t.last(who), step(t), car.x, s, Act::Riding(ride));
            t.say(who, play(state)).unwrap();
            t.last(who) == state
        };
        assert!(rides(&mut t, 1, car.s));
        // One seat in this one. Whoever comes second did nothing wrong.
        assert!(!rides(&mut t, 2, car.s) && t.seat(2).strikes == 0);
        let seats = |t: &Table, who: usize| t.news(who).last().unwrap().seats;
        t.wait(0.1);
        assert_eq!((seats(&t, 1), seats(&t, 2)), (1, 0));
        // Nobody drives into their own passenger.
        let road = sim::Road::CarMeet;
        assert!(t.seat(1).obstacle(road, step(&t)).is_none() && t.seat(2).obstacle(road, step(&t)).is_some());
        // Fast across the lot, both of them.
        for i in 1..=10 {
            t.wait(0.1);
            let s = car.s + i * 300;
            let state = State { tick: step(&t), body: Body::Driving(Car { s, speed: 30_00, ..car }), ..t.last(0) };
            t.say(0, play(state)).unwrap();
            assert!(rides(&mut t, 1, s));
        }
        assert_eq!((t.seat(0).strikes, t.seat(1).strikes), (0, 0));
        // Not once the driver has blocked them.
        t.rooms.rooms.values_mut().next().unwrap().seats[0].shunned = vec![t.seats[1].0.player];
        assert!(!rides(&mut t, 1, car.s + 30_00) && t.seat(1).strikes == 0);
        t.wait(0.1);
        assert_eq!((seats(&t, 1), seats(&t, 2)), (0, 0));
        let out = foot(&t.last(1), step(&t), car.x + 180, car.s + 30_00, Act::Free);
        t.say(1, play(out)).unwrap();
        assert!(t.last(1) == out && t.seat(1).strikes == 0);
        t.wait(0.1);
        assert_eq!(seats(&t, 2), 1, "the seat is free again");
    }

    /// The host closes a meet in the middle of a hand, while somebody isn't connected, and starts another one right after it.
    #[test]
    fn everybody_hears_once_how_their_hand_ended() {
        let mut t = Table::new(3);
        t.wait(10.0);
        let setup = Setup { road: sim::Road::Casino.index(), ..t.room().setup };
        t.say(0, ToServer::Setup(setup)).unwrap();
        t.start();
        let ids = [0, 1, 2].map(|who: usize| t.seats[who].0.player);
        (0..3).for_each(|who| t.say(who, ToServer::Poker(protocol::poker::Wish::Sit(who as u8, 1000))).unwrap());
        // The computer has its cards already, so the others are in on the next hand at the latest.
        for _ in 0..4000 {
            t.wait(0.25);
            let poker = t.room().poker.unwrap();
            let turn = poker.turn().and_then(|at| poker.seats[at]).filter(|s| !s.bot);
            let all = ids.iter().all(|id| poker.seat_of(*id).is_some_and(|at| poker.is_in(at)));
            if let Some(who) = turn.and_then(|s| ids.iter().position(|id| *id == s.player)) {
                if all && poker.pot() >= 150 {
                    break;
                }
                let then = poker.turn().and_then(|at| poker.moment(at)).unwrap();
                t.say(who, ToServer::Poker(protocol::poker::Wish::Play(protocol::poker::Choice::Call, then))).unwrap();
            }
            // Somebody else has the chair that they wanted.
            for who in (0..3).filter(|who| poker.seat_of(ids[*who]).is_none()) {
                if let Some(at) = (0..4).find(|at| poker.is_free(*at)) {
                    t.say(who, ToServer::Poker(protocol::poker::Wish::Sit(at as u8, 1000))).unwrap();
                }
            }
        }
        let poker = t.room().poker.unwrap();
        let put = |id: u8| poker.seats[poker.seat_of(id).unwrap()].unwrap().put as i32;
        assert!(poker.pot() >= 150 && ids.iter().all(|id| poker.seat_of(*id).is_some()), "{poker:?}");
        let last = |t: &Table, who: usize| drain(t, who).into_iter().filter_map(|m| if let protocol::ToClient::Room(room) = m { Some(room) } else { None }).last().unwrap();
        (0..3).for_each(|who| drop(drain(&t, who)));
        let key = t.seats[2].0.clone();
        t.rooms.disconnected(t.now, &key);
        // A hand at the other table had ended before that, and the seat there is free again.
        let before = protocol::cards::Settled { round: 5, paid: 100 };
        let party = t.rooms.rooms.values_mut().next().unwrap();
        party.pit.get_or_insert_default().table.last.push((ids[2], before));
        party.bunker.plays.push(protocol::slots::Play { player: ids[1], ..Default::default() });
        t.say(0, ToServer::CloseMeet).unwrap();
        // That table has nothing left to play for, but at this one all of it goes on, and nobody gets a bet back.
        let other = last(&t, 1);
        assert!(other.closes && other.table.is_none() && matches!(other.phase, Phase::Playing { .. }));
        assert!(other.poker.is_some_and(|p| p.round == poker.round && p.stage == poker.stage && p.pot() == poker.pot()));
        let mut line = 2;
        for quarter in 1.. {
            // Nobody says anything more, so their time runs out.
            t.wait(0.25);
            if t.room().phase == Phase::Lobby {
                break;
            }
            assert!(quarter < 2000 && t.room().poker.is_some_and(|p| p.round == poker.round), "no other hand begins");
            if quarter % 40 == 0 {
                // The line is there for a moment, or the seat would be given up.
                line = t.enter("P2", Enter::Resume { code: key.code.clone(), token: t.seat(line).token }).unwrap();
                let key = t.seats[line].0.clone();
                t.rooms.disconnected(t.now, &key);
            }
        }
        assert!(t.party().bunker.plays.is_empty(), "no machine goes on in the next meet");
        let (host, other) = (last(&t, 0), last(&t, 1));
        assert!(host.phase == Phase::Lobby && !host.closes && host.poker.is_none() && other.poker.is_none());
        let end = |room: &Room| *room.settled.last().unwrap();
        for (room, id) in [(&host, ids[0]), (&other, ids[1])] {
            assert!(end(room).round == poker.round && end(room).paid >= -put(id), "{room:?}");
        }
        t.say(0, ToServer::Start).unwrap();
        let back = t.enter("P2", Enter::Resume { code: key.code.clone(), token: t.seat(line).token }).unwrap();
        // Already in the first thing that they hear.
        let crate::outbox::Next::Send(first) = t.seats[back].1.next(Instant::now()) else { panic!() };
        let Ok(Greeting::Welcome { room: first, .. }) = protocol::decode_greeting(&first) else { panic!() };
        let room = last(&t, back);
        assert!(first.settled == room.settled && room.settled.contains(&before));
        assert!(matches!(room.phase, Phase::Playing { .. }) && !room.closes && end(&room).round == poker.round && end(&room).paid >= -put(ids[2]));
        // Whoever comes in later hears nothing of it.
        let new = t.enter("New", join(&t.room().code, "")).unwrap();
        assert!(last(&t, new).settled.is_empty() && t.room().settled.is_empty());
    }

    #[test]
    fn closing_a_meet_lets_a_bonus_end() {
        use protocol::slots::{Bunker, Wish};
        let mut t = Table::new(3);
        t.wait(10.0);
        let setup = Setup { road: sim::Road::Casino.index(), ..t.room().setup };
        t.say(0, ToServer::Setup(setup)).unwrap();
        t.start();
        t.say(1, ToServer::Slots(Wish::Sit(3))).unwrap();
        t.say(2, ToServer::Slots(Wish::Sit(4))).unwrap();
        t.say(2, ToServer::Slots(Wish::Pull)).unwrap();
        t.wait(5.0);
        let party = t.rooms.rooms.values_mut().next().unwrap();
        let until = party.step_now().unwrap() + 2 * TICK_RATE;
        party.bunker.plays[0].bunker = Some(Bunker { dig: 0, won: 2, picked: None, until });
        // Whatever that pull has brought, it is over.
        (party.bunker.plays[1].bunker, party.bunker.plays[1].roll) = (None, None);
        let pull = party.bunker.plays[1].pull;
        t.say(0, ToServer::CloseMeet).unwrap();
        t.say(1, ToServer::Slots(Wish::Dig(2))).unwrap();
        assert!(t.room().closes && t.room().slots[0].bunker.is_some_and(|b| b.picked.is_some()));
        // Nobody else can begin one meanwhile, or this could go on and on.
        t.say(2, ToServer::Slots(Wish::Pull)).unwrap();
        assert_eq!(t.room().slots[1].pull, pull);
        t.say(2, ToServer::Slots(Wish::Rise)).unwrap();
        t.say(2, ToServer::Slots(Wish::Sit(5))).unwrap();
        assert_eq!(t.room().slots.len(), 1);
        // Three times at most, with the time to choose and to look.
        t.wait(60.0);
        assert!(t.room().phase == Phase::Lobby);
    }

    impl Table {
        /// An evening that has just begun.
        fn evening(players: usize) -> Self {
            let mut t = Self::new(players);
            let setup = Setup { evening: protocol::Evening::Whole, silly: Some(protocol::Silly { rule: Rule::Ice, leader: 0 }), ..t.room().setup };
            t.say(0, ToServer::Setup(setup)).unwrap();
            assert_eq!((t.room().setup.event(), t.room().setup.silly), (Event::PARTY, None), "players don't choose the rules");
            t.start();
            t
        }

        fn stage(&self) -> Stage {
            self.room().night.expect("an evening").stage
        }

        /// The event ends, with these in this order. Everybody else doesn't get to the end.
        fn event(&mut self, order: &[usize]) {
            let code = self.seats[0].0.code.clone();
            let ids: Vec<u8> = order.iter().map(|&who| self.seats[who].0.player).collect();
            let party = self.rooms.rooms.get_mut(&code).unwrap();
            for seat in party.seats.iter_mut().filter(|s| s.playing) {
                let place = ids.iter().position(|id| *id == seat.id);
                let nth = place.unwrap_or(9) as u32;
                let finish = Finish { ticks: 9000 + nth, strokes: 3, style_strokes: 0, helped: false };
                seat.result = Some(Score { finish, holed: place.is_some(), won: None, points: 900 - nth });
            }
            party.end_if_done();
        }

        fn points(&self) -> Vec<u8> {
            self.room().players.iter().map(|p| protocol::total(&p.points)).collect()
        }

        /// To where somebody picks, with nobody in a hurry.
        fn picking(&mut self) -> (u8, Vec<Rule>) {
            self.wait(9.5);
            let Stage::Picking { picker, offers, .. } = self.stage() else { panic!("{:?}", self.stage()) };
            (picker, offers.into_iter().flatten().collect())
        }
    }

    use protocol::{Rule, Stage};

    #[test]
    fn an_evening_has_points_and_whoever_is_last_picks_the_next_rule() {
        let mut t = Table::evening(3);
        let tray = Arc::new(Tray::default());
        t.rooms.rooms.values_mut().for_each(|p| p.tray = Some(tray.clone()));
        assert_eq!((t.room().night.unwrap().event, t.room().setup.silly), (0, None));
        t.event(&[0, 1, 2]);
        assert_eq!((t.points(), t.room().phase), (vec![5, 3, 2], Phase::Between));
        // Nobody can change anything now, or pick before it is time.
        for message in [ToServer::Setup(t.room().setup), ToServer::Start, ToServer::PickRule(0)] {
            t.say(0, message).unwrap();
            assert_eq!(t.notice(0), Some(Notice::NotNow));
        }
        (0..3).for_each(|who| t.say(who, ToServer::Ready(true)).unwrap());
        let Stage::Picking { picker: 2, offers, .. } = t.stage() else { panic!("{:?}", t.stage()) };
        let offers: Vec<Rule> = offers.into_iter().flatten().collect();
        let next = t.room().night.unwrap().next().unwrap();
        let fits = |r: &Rule| r.suits(&Setup { mode: next.mode, road: next.road, carts: false, evening: protocol::Evening::Part, ..t.room().setup });
        assert!(offers.len() == 3 && offers.iter().all(fits) && offers.iter().filter(|r| r.is_for_leader()).count() < 2, "{offers:?}");
        for (who, which) in [(0, 0), (1, 1), (2, 3), (2, 255)] {
            t.say(who, ToServer::PickRule(which)).unwrap();
            assert_eq!(t.notice(who), Some(Notice::NotNow), "{who} picks {which}");
        }
        t.say(2, ToServer::PickRule(1)).unwrap();
        assert!(matches!(t.stage(), Stage::Reveal { silly, by: 2, .. } if silly.rule == offers[1] && silly.leader == 0));
        t.wait(5.0);
        let room = t.room();
        assert!(matches!(room.phase, Phase::Playing { .. }) && room.setup.silly.unwrap().rule == offers[1] && room.setup.event() == next);

        // Level on points, whoever did better last is ahead. Both that are level at the end of it share a place.
        t.event(&[1, 0, 2]);
        assert_eq!(t.points(), [8, 8, 4]);
        let order: Vec<u8> = protocol::standings(&t.room().players, |p| &p.points).iter().map(|p| p.1.id).collect();
        assert_eq!(order, [1, 0, 2]);
        // Whoever takes too long has it picked for them, and never what was there before.
        assert_eq!(t.picking().0, 2);
        t.wait(12.5);
        assert!(matches!(t.stage(), Stage::Reveal { silly, by: NOBODY, .. } if silly.leader == 1 && silly.rule != offers[1]));
        t.wait(5.0);

        t.event(&[1, 2]);
        t.picking();
        t.wait(18.0);
        t.event(&[2, 1, 0]);
        t.picking();
        t.wait(18.0);
        assert_eq!((t.points(), t.room().night.unwrap().event), (vec![12, 16, 12], 4));
        // Everything is still possible: the last one is worth twice as much.
        t.event(&[2, 0, 1]);
        let card = t.over().unwrap();
        assert_eq!((card.night.unwrap().stage, card.players.iter().map(|p| protocol::total(&p.points)).collect::<Vec<_>>()), (Stage::Over, vec![18, 20, 22]));
        let room = t.room();
        assert_eq!((room.phase, room.setup.event(), room.night), (Phase::Lobby, Event::PARTY, None));
        assert_eq!(room.players.iter().map(|p| (p.wins, protocol::total(&p.points))).collect::<Vec<_>>(), [(0, 0), (0, 0), (1, 0)]);
        assert!(tray.take().is_empty(), "none of it is for a leaderboard");
    }

    #[test]
    fn an_evening_goes_on_without_those_who_leave_and_they_can_come_back() {
        let mut t = Table::evening(4);
        let code = t.room().code;
        let token = t.seat(3).token;
        t.rooms.recognize(&code, &token, [3; 16], t.now);
        t.event(&[3, 0, 1, 2]);
        assert_eq!(t.picking().0, t.seats[2].0.player);
        // The one who picks is gone, so the next to last does, with some time for it.
        t.say(2, ToServer::Leave).unwrap();
        t.wait(0.25);
        assert!(matches!(t.stage(), Stage::Picking { picker, .. } if picker == t.seats[1].0.player));
        // Whoever is first leaves in the middle of an event, and so does the host.
        t.say(1, ToServer::PickRule(0)).unwrap();
        t.wait(5.0);
        t.say(3, ToServer::Leave).unwrap();
        t.say(0, ToServer::Leave).unwrap();
        assert_eq!(t.room().host, t.seats[1].0.player);
        // Somebody new watches, and somebody comes back. Both are in the next event.
        let new = t.enter("New", join(&code, "")).unwrap();
        t.say(new, ToServer::Watch(true)).unwrap();
        let back = t.enter("P3", join(&code, "")).unwrap();
        let token = t.seat(back).token;
        t.rooms.recognize(&code, &token, [3; 16], t.now);
        t.event(&[1]);
        assert_eq!(t.room().players.iter().map(|p| (p.name.as_str(), protocol::total(&p.points))).collect::<Vec<_>>(), [("P1", 7), ("New", 0), ("P3", 5)]);
        assert_eq!(t.picking().0, t.seats[new].0.player);
        t.say(new, ToServer::PickRule(0)).unwrap();
        t.wait(5.0);
        assert!(t.room().players.iter().all(|p| p.playing));
        // With only one left there is nobody to beat: that is the end of it.
        t.event(&[1, new, back]);
        t.say(new, ToServer::Leave).unwrap();
        t.say(back, ToServer::Leave).unwrap();
        t.wait(0.25);
        let room = &t.rooms.rooms[&code];
        assert!(room.phase == Phase::Lobby && room.card.as_ref().unwrap().night.unwrap().stage == Stage::Over);
        assert_eq!(room.seats[0].wins, 0, "nobody wins alone");

        // The points of two players are not put together.
        let mut t = Table::evening(4);
        let (code, leaves, stays) = (t.room().code, t.seat(3).token, t.seat(1).token);
        t.rooms.recognize(&code, &leaves, [3; 16], t.now);
        t.event(&[3, 1, 0, 2]);
        t.picking();
        t.wait(18.0);
        t.event(&[1, 3, 0, 2]);
        assert_eq!((t.points()[1], t.points()[3]), (8, 8));
        t.say(3, ToServer::Leave).unwrap();
        t.rooms.recognize(&code, &stays, [3; 16], t.now);
        assert_eq!(t.points()[1], 8);
    }

    /// One frame of a room, and of all its bots.
    fn step(t: &mut Table, crew: &mut crate::bots::Crew, hired: &std::sync::mpsc::Receiver<Hired>) {
        t.now += SECOND / 60;
        t.rooms.tick(t.now);
        hired.try_iter().for_each(|h| crew.hire(h));
        let rooms = std::cell::RefCell::new(&mut t.rooms);
        let now = t.now;
        crew.work(now, |key: &Key, message: ToServer| rooms.borrow_mut().receive(now, key, message), |key| panic!("{key:?} gave up"));
    }

    /// What bots do under every silly rule has to pass all checks: a game that keeps to the rule must never
    /// look like a cheat.
    #[test]
    fn silly_rules_never_look_like_cheats() {
        let play = |rule: Rule, mode: Mode, road: sim::Road| {
            let (mut t, mut crew, hired, code) = with_bots(mode, road.index(), Bots { count: 3, skill: Skill::Normal }, Config::default());
            t.enter("A", join(&code, "")).unwrap();
            let setup = &mut t.rooms.rooms.get_mut(&code).unwrap().setup;
            (setup.contact, setup.carts) = (false, false);
            assert!(rule.suits(setup), "{rule:?} on {road:?}");
            *setup = rule.bend(*setup, 1);
            t.say(0, ToServer::Ready(true)).unwrap();
            // Any less, or fewer bots, and it misses a high ball or a deep hole now and then.
            for _ in 0..60 * 70 {
                step(&mut t, &mut crew, &hired);
                let party = &t.rooms.rooms[&code];
                assert!(party.seats.iter().all(|s| s.strikes == 0), "{rule:?} on {road:?}: {:?}", party.seats.iter().map(|s| (s.strikes, s.last, s.ball)).collect::<Vec<_>>());
            }
            let party = &t.rooms.rooms[&code];
            println!("{rule:?} {mode:?} on {road:?}: {:?}", party.seats.iter().filter(|s| s.bot.is_some()).map(|s| (s.playing_in, s.position() / 100, s.ball.strokes, s.lives.deaths, s.run.best())).collect::<Vec<_>>());
        };
        use sim::Road::*;
        std::thread::scope(|scope| {
            for rule in Rule::ALL {
                let (mode, road) = match rule {
                    Rule::Carts => (Mode::Golf, PuttPalace),
                    Rule::MoonBall => (Mode::Golf, QuarryDrop),
                    Rule::Bus | Rule::FullTank => (Mode::Race, CutUp),
                    Rule::Mirror | Rule::RushHour => (Mode::Golf, CoastBends),
                    _ => (Mode::Race, RoughSide),
                };
                scope.spawn(move || play(rule, mode, road));
            }
        });
    }

    /// Nor does anybody whom a belt, the wind or the wheels of a jet move along.
    #[test]
    fn nobody_looks_like_a_cheat_at_the_airport() {
        let play = |mode: Mode| {
            let (mut t, mut crew, hired, code) = with_bots(mode, sim::Road::FinalApproach.index(), Bots { count: 1, skill: Skill::Hard }, Config::default());
            t.enter("A", join(&code, "")).unwrap();
            t.say(0, ToServer::Ready(true)).unwrap();
            for _ in 0..60 * 110 {
                step(&mut t, &mut crew, &hired);
                let party = &t.rooms.rooms[&code];
                assert!(party.seats.iter().all(|s| s.strikes == 0), "{mode:?}: {:?}", party.seats.iter().map(|s| (s.strikes, s.last, s.ball)).collect::<Vec<_>>());
                if party.seats.iter().any(|s| s.bot.is_some() && s.result.is_some()) {
                    break;
                }
            }
            let party = &t.rooms.rooms[&code];
            let far: Vec<_> = party.seats.iter().filter(|s| s.bot.is_some()).map(|s| (s.position() / 100, s.ball.strokes, s.result.is_some())).collect();
            println!("{mode:?}: {far:?}");
            assert!(mode == Mode::Golf || far.iter().any(|f| f.2), "{far:?}");
        };
        std::thread::scope(|scope| [Mode::Golf, Mode::Race].map(|mode| scope.spawn(move || play(mode))).map(|t| t.join().unwrap()));
    }

    /// The same down the hill, where everything is faster than its engine could ever make it. Whoever gets
    /// down has something for it, and after the last round the lobby is as it was.
    #[test]
    fn nobody_looks_like_a_cheat_down_the_hill() {
        let play = |rule: Rule, mode: Mode, rounds: u8| {
            let (mut t, mut crew, hired, code) = with_bots(mode, sim::Road::Downhill.index(), Bots { count: 3, skill: Skill::Hard }, Config::default());
            t.enter("A", join(&code, "")).unwrap();
            let party = t.rooms.rooms.get_mut(&code).unwrap();
            party.setup = party.setup.tidy();
            let before = party.setup.event();
            t.say(0, ToServer::Ready(true)).unwrap();
            while t.room().night.is_none() {
                step(&mut t, &mut crew, &hired);
            }
            assert!(matches!(t.room().phase, Phase::Playing { .. }) && t.room().setup.silly.is_none(), "the first round is plain");
            let party = t.rooms.rooms.get_mut(&code).unwrap();
            party.tonight.as_mut().unwrap().only(rule);
            party.phase = Phase::Between;
            while t.room().night.is_some_and(|n| n.event < rounds) {
                step(&mut t, &mut crew, &hired);
                let party = &t.rooms.rooms[&code];
                assert!(party.seats.iter().all(|s| s.strikes == 0), "{rule:?} {mode:?}: {:?}", party.seats.iter().map(|s| (s.strikes, s.playing_in, s.last, s.ball)).collect::<Vec<_>>());
                assert!(t.now < 18 * 60 * SECOND, "{:?}", t.room().night);
            }
            let room = t.over().cloned().unwrap_or_else(|| t.room());
            println!("{rule:?} {mode:?}, {} s: {:?}", t.now / SECOND, room.players.iter().map(|p| (CarKind::from_index(p.car), p.points)).collect::<Vec<_>>());
            let down = room.players.iter().filter(|p| p.bot && p.points[0] >= 2).count();
            assert!(down >= 2, "{rule:?} {mode:?}: only {down} bots got down");
            assert_eq!(room.players[0].points[0], 0, "who never moves gets nothing");
            if rounds == protocol::HILL_ROUNDS as u8 {
                assert_eq!((t.room().phase, t.room().night, t.room().setup.event()), (Phase::Lobby, None, before));
            }
        };
        std::thread::scope(|scope| {
            for (i, rule) in Rule::HILL.into_iter().enumerate() {
                scope.spawn(move || play(rule, [Mode::Race, Mode::Golf][i % 2], 1));
            }
            scope.spawn(move || play(Rule::Fore, Mode::Golf, 1));
            scope.spawn(move || play(Rule::Mixed, Mode::Golf, protocol::HILL_ROUNDS as u8));
        });
    }
}
