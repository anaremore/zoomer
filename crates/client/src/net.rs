//! The client's side of multiplayer. The menus read [`Session`] and send
//! [`Request`]s; the networking code is the only writer of `Session`.

mod auto;
mod browse;
mod client;
mod clock;
mod link;
mod office;
mod onlook;
#[cfg(test)]
pub mod tests;
mod track;
pub mod view;
mod visit;

use bevy::{app::AppExit, prelude::*, time::Real};

use protocol::{Gate, House, Password};

use crate::{
    Game,
    settings::{MatchSetup, Screen, Settings},
    signals::Signals,
};
pub use auto::Auto;
pub use client::{from_wire, to_wire};
pub use link::{dial, film, is_readable, known_as};
pub use office::{Job, News, Office};
pub use visit::{Errand, Tidings, Visit};
use browse::Browser;
use client::Client;

pub const MAX_PLAYERS: usize = protocol::MAX_PLAYERS;
/// Zoomer's own server, where anybody may play. Nothing goes there before somebody has chosen it.
pub const HOME: &str = "zoomer.naremore.com";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Offline,
    Connecting,
    Lobby,
    Playing,
    /// An event of Party Night is over and the next one comes: points, and a rule to pick.
    Between,
    /// Everyone has holed out or run out of time, and we still look at how it went. The lobby
    /// goes on meanwhile.
    Results,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub id: u8,
    /// Who they are, whatever they call themselves. None until they have proven it.
    pub who: Option<identity::friends::Code>,
    pub name: String,
    /// Index into the player colors, unique within a room.
    pub color: u8,
    pub car: sim::CarKind,
    pub driver: crate::people::Character,
    pub plate: crate::plate::Plate,
    /// What they have on from the shop.
    pub wear: crate::shop::Wear,
    /// What the bobble heads on their dashboard need: how often they cut up traffic, and who they beat last.
    pub cuts: u32,
    pub rival: Option<crate::people::Character>,
    /// The server plays them.
    pub bot: bool,
    pub ready: bool,
    pub connected: bool,
    /// Lost, or did nothing for minutes. A countdown doesn't wait for them.
    pub away: bool,
    /// Still looks at the results of the last match.
    pub reading: bool,
    /// What they would like to play next.
    pub suggests: Option<protocol::Event>,
    /// In this match. With `sim::LIVES` of them they are out.
    pub deaths: u8,
    pub playing: bool,
    /// Sees the match without being in it.
    pub watching: bool,
    /// Matches won in this lobby.
    pub wins: u8,
    /// What they have on the card of mini golf.
    pub card: protocol::Card,
    /// In Cut Up, the best run of this match that is over.
    pub best: u32,
    /// Of Party Night, for each event so far.
    pub points: [u8; protocol::EVENTS],
    pub result: Option<PlayerResult>,
}

impl Player {
    /// Out of the match for good, and only on its card.
    pub fn has_left(&self) -> bool {
        self.playing && !self.connected && self.result.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerResult {
    pub time: f32,
    pub strokes: u32,
    pub style_strokes: u32,
    pub score: f32,
    /// Of the best run in Cut Up.
    pub points: u32,
    pub holed: bool,
    /// The special car they finished in, which the server says is theirs.
    pub won: Option<sim::CarKind>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub code: String,
    pub you: u8,
    pub host: u8,
    pub setup: MatchSetup,
    /// The hole of mini golf that is on, or comes next.
    pub green: Option<protocol::Green>,
    /// During Party Night, and on the card at its end.
    pub night: Option<protocol::Night>,
    pub players: Vec<Player>,
    /// Who hears whom during a match.
    pub hear: protocol::Hear,
    pub name: String,
    /// Others need a password to get in.
    pub locked: bool,
    /// How many players fit in.
    pub seats: u8,
    /// How many the server should fill free seats with.
    pub bots: protocol::Bots,
    /// The next match starts in a moment. See `Session::starts_in`.
    pub counts: bool,
    /// Who is the robber in this round of Getaway.
    pub heist: Option<protocol::Heist>,
    /// The one in the casino.
    pub table: Option<protocol::cards::Table>,
    pub poker: Option<protocol::poker::Table>,
    pub slots: Vec<protocol::slots::Play>,
    /// What plays at the mall.
    pub dj: Option<protocol::dj::Show>,
    /// What we hold there.
    pub hole: Option<[protocol::cards::Card; 2]>,
    /// How our hand ended when the last meet was closed.
    pub settled: Vec<protocol::cards::Settled>,
    /// The host closes the meet, once the hands that are on are over.
    pub closes: bool,
}

/// The lobby we were in last, for as long as the game runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Left {
    pub server: String,
    pub code: String,
    pub name: String,
}

impl Room {
    /// What everybody has on right now.
    pub fn wears(&self) -> Vec<(u8, crate::shop::Wear)> {
        self.players.iter().map(|p| (p.id, p.wear)).collect()
    }

    /// The same room with what they had on back then. Whoever wasn't there yet keeps what they have.
    pub fn as_worn(mut self, then: &[(u8, crate::shop::Wear)]) -> Self {
        for p in &mut self.players {
            p.wear = then.iter().find(|(id, _)| *id == p.id).map_or(p.wear, |t| t.1);
        }
        self
    }

    /// Best first: in the match that was played here, or in the whole of Party Night once that is over.
    pub fn ranking(&self) -> Vec<&Player> {
        if self.is_ceremony() {
            return self.standings().into_iter().map(|s| s.1).collect();
        }
        crate::menu::pages::ranking(&self.players, self.setup.mode)
    }

    /// The final card of Party Night.
    pub fn is_ceremony(&self) -> bool {
        self.night.is_some_and(|n| n.stage == protocol::Stage::Over)
    }

    /// Everybody of Party Night with their place, from 0. Whoever is level shares one.
    pub fn standings(&self) -> Vec<(usize, &Player)> {
        protocol::standings(&self.players, |p| &p.points)
    }

    /// False in the server's own lobbies, where matches start by themselves.
    pub fn hosted(&self) -> bool {
        self.host != protocol::NOBODY
    }
}

/// How the search for lobbies is going.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Find {
    #[default]
    Looking,
    Online,
    /// Why there is no list, in plain words. We keep trying.
    Offline(String),
}

/// The server's lobbies, while the player looks for a game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listing {
    pub find: Find,
    /// Whether the whole server wants a password first. `Wrong` and `TooMany` stay until
    /// the next try.
    pub gate: Gate,
    /// The password is on its way.
    pub checking: bool,
    pub house: House,
    /// Everyone in a lobby, and how many there can be.
    pub players: u16,
    pub max_players: u16,
    pub lobbies: Vec<protocol::Lobby>,
    /// This many more are not in the list.
    pub more: u16,
    pub may_create: bool,
    pub ping_ms: Option<f32>,
}

/// Something that was said.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub number: u32,
    pub from: u8,
    pub name: String,
    pub color: u8,
    pub text: String,
    /// One of the ready-made phrases, which also show up over the car.
    pub phrase: bool,
    /// When it got here.
    pub at: std::time::Instant,
}

/// Lines of chat kept for reading back.
const CHAT_KEPT: usize = 200;

/// Another player's car and ball, already smoothed for this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Remote {
    pub id: u8,
    /// Their place on the grid.
    pub slot: u8,
    pub kind: sim::CarKind,
    pub car: sim::Vec3,
    pub car_speed: f32,
    /// How fast they go across and along the road, in the car or on foot.
    pub velocity: (f32, f32),
    /// Direction of travel compared to the road, and how far the body is turned
    /// away from it. As in `sim::Car`.
    pub yaw: f32,
    pub drift: f32,
    /// Angle of the front wheels.
    pub steered: f32,
    /// How a bike stands: to the right, and with its front wheel up. On a hilly road the same of a car.
    pub lean: f32,
    pub pitch: f32,
    /// How high a car is there, and whether it lies on its side or roof.
    pub up: f32,
    pub lies: bool,
    /// Whether a bike has both wheels in the air: see `protocol::Pose`.
    pub flies: bool,
    pub boosting: bool,
    pub horn: bool,
    pub siren: bool,
    pub crashed: bool,
    /// The step of their last bad crash, 0 before the first one.
    pub crash: u32,
    /// Where they look: to the right and up from straight ahead, in radians.
    pub gaze: (f32, f32),
    /// Out of the car. `car` is then where they are.
    pub foot: Option<sim::Walker>,
    /// Whether they are flying out of a crash, or a ghost and on what.
    pub life: sim::Life,
    /// The number of the vehicle they drive, or drove last.
    pub ride: u32,
    /// What is broken on their car.
    pub damage: sim::Damage,
    /// How far they have really come, over all laps. On the oval `car` is on the lap that brings them closest to us.
    pub gone: f32,
    pub ball: sim::Vec3,
    pub ball_speed: f32,
    /// We can hit their ball.
    pub hits: bool,
    /// Our car can run into theirs right now.
    pub solid: bool,
}

impl Remote {
    /// How their car lies on a hilly road.
    pub fn tilt(&self) -> sim::Tilt {
        sim::Tilt { roll: self.lean, pitch: self.pitch, ..Default::default() }
    }

    /// Their car as we know it.
    pub fn sits_in(&self) -> sim::Car {
        let mut car = sim::Car::new(self.kind).leaning(self.lean, self.pitch);
        if self.kind.is_bike() {
            car.fall.y = self.up;
            if self.flies {
                car = car.flying(self.up, self.lean, self.pitch);
            }
        } else if self.up != 0.0 || self.lies {
            car = car.tilted(self.up, self.tilt());
        }
        (car.x, car.s, car.speed) = (self.car.x, self.car.s, self.car_speed);
        (car.yaw, car.drift) = (self.yaw, self.drift);
        car
    }
}

/// How it goes for one of the others in Cut Up, however far away they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Runner {
    pub id: u8,
    /// Where they are, as seen from our lap of the road.
    pub s: f32,
    /// Of the run they are on, or were on last.
    pub points: u32,
    pub going: bool,
}

/// Others who are further away than this on the endless highway are not drawn.
const IN_SIGHT: f32 = 1300.0;

#[derive(Resource, Default)]
pub struct Session {
    pub status: Status,
    /// The server is in this very game, and nobody else can come.
    pub alone: bool,
    pub room: Option<Room>,
    /// How the last match ended, while `status` is `Results`. `room` is already about the next one.
    pub card: Option<Room>,
    /// Where we could go back to, once we are out of it.
    pub left: Option<Left>,
    pub remotes: Vec<Remote>,
    /// Everybody else in a match of Cut Up.
    pub runners: Vec<Runner>,
    /// What our world called `World::base` when it was last asked. The places of the others count from there.
    pub base: i32,
    /// Shown to the player, in plain words.
    pub error: Option<String>,
    /// How good the connections of those in the lobby are who have been measured, ours too.
    pub signals: Vec<(u8, protocol::Signal)>,
    /// Players in this lobby that the server has a report about from us.
    pub reported: Vec<u8>,
    /// DJ Mulligan has just turned down a tip. `lot::dj` says so.
    pub no_tip: bool,
    /// Nothing has come from the server for a moment, though the connection isn't lost yet.
    pub silent: bool,
    /// A match is running that you joined too late for. `status` is `Lobby`.
    pub waiting: bool,
    /// We see that match all the same. `status` is `Playing`.
    pub watching: bool,
    /// We are at a meet, but its place is still being made. `status` stays as it was until then.
    pub arrives: bool,
    /// The connection dropped and is being restored. `status` stays as it was.
    pub reconnecting: bool,
    /// Seconds until the match ends, once somebody has finished.
    pub time_left: Option<f32>,
    /// Oldest first.
    pub chat: Vec<Said>,
    /// Who has begun or ended what since the last frame. `emotes` takes them out.
    pub emoted: Vec<(u8, Option<protocol::Emote>)>,
    /// What the server we are on is called and allows.
    pub house: House,
    /// Only while the player looks for a game.
    pub listing: Listing,
    /// Code of the lobby that wants a password, or didn't like the last one.
    pub locked: Option<String>,
    /// What we said to get into this lobby, or gave it when we opened it.
    pub password: Option<protocol::Password>,
    /// Seconds until the next match starts, in a lobby without a host or after the host has said so.
    pub starts_in: Option<f32>,
    /// Seconds until Party Night goes on by itself.
    pub night_left: Option<f32>,
}

impl Session {
    /// Our best run of Cut Up in this match, among those that are over.
    pub fn own_best(&self) -> u32 {
        self.room.as_ref().and_then(|r| r.players.iter().find(|p| p.id == r.you)).map_or(0, |p| p.best)
    }

    /// Follows our world to another lap. Call whenever it may have moved.
    pub fn rebase(&mut self, world: &sim::World) {
        let by = (std::mem::replace(&mut self.base, world.base()) - self.base) as f32;
        if by != 0.0 {
            self.remotes.iter_mut().for_each(|r| r.car.s += by);
            self.runners.iter_mut().for_each(|r| r.s += by);
        }
    }

    /// How good this player's connection is, if that is known.
    pub fn signal(&self, id: u8) -> Option<protocol::Signal> {
        self.signals.iter().find(|s| s.0 == id).map(|s| s.1)
    }

    /// The room as it was in the match on the screen, also once that is over.
    pub fn played(&self) -> Option<&Room> {
        self.card.as_ref().filter(|_| self.status == Status::Results).or(self.room.as_ref())
    }
}

#[derive(Message, Clone, Debug, PartialEq)]
pub enum Request {
    Create,
    /// Against bots, without any server but our own.
    Alone(MatchSetup, protocol::Bots),
    Join(String),
    /// The same with everything the player can choose. Empty means the usual name
    /// and no password.
    Open { name: String, password: Password },
    Unlock { code: String, password: Password },
    /// By invitation of a friend, which is good for once and needs no password.
    Invited { code: String, pass: protocol::Token },
    /// The password of the whole server. Remembered until the game closes, never saved.
    Knock(Password),
    SetReady(bool),
    SetColor(u8),
    SetCar(sim::CarKind),
    /// Host only.
    SetSetup(MatchSetup),
    /// Host only.
    Start,
    /// From the results back to the lobby.
    Back,
    /// For the host: what we would like to play next.
    Suggest(Option<protocol::Event>),
    /// Host only: start in ten seconds, ready or not, or don't after all.
    Countdown(bool),
    /// Host only.
    Remove(u8),
    /// Host only.
    MakeHost(u8),
    /// Tells whoever runs the server about a player.
    Report(u8, protocol::Why),
    /// The match that is running without us, or no more of it.
    Watch(bool),
    Leave,
    Say(protocol::Say),
    /// Waves or dances. None ends it early.
    Emote(Option<protocol::Emote>),
    /// Host only.
    SetHear(protocol::Hear),
    /// Host only.
    SetBots(protocol::Bots),
    /// Host only: everybody goes from the meet back to the lobby.
    CloseMeet,
    /// At the table in the casino.
    Table(protocol::cards::Wish),
    Poker(protocol::poker::Wish),
    Slots(protocol::slots::Wish),
    /// One of `protocol::dj::SONGS`.
    Song(u8),
    /// The same for a tip.
    Tip(protocol::dj::Favor),
    /// Done with this hole of mini golf, and no need to wait for bots.
    GoOn(u8),
    /// One of the rules on offer for the next event of Party Night, by its place.
    PickRule(u8),
}

/// The connection, for the few places outside this module that need it. Then a meet that we are in already, while its
/// place is still being made.
#[derive(Resource, Default)]
pub struct Online(Client, Option<MatchSetup>);

/// What [`Online::due`] wants from the game this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Due {
    /// Steps to run, to keep the world on the server's clock.
    pub steps: u32,
    /// How many of them the player steers. After a long hitch the car coasts
    /// through the rest instead of repeating an old input.
    pub steered: u32,
    /// How far the clock is from the step before the last one to that, 0..1, for the picture.
    pub part: f32,
}

/// Steps per frame at most. After a hitch longer than this many steps the
/// world catches up over several frames.
const MAX_STEPS: u32 = 2 * sim::TICK_RATE;
const MAX_STEERED: u32 = sim::TICK_RATE / 4;

impl Online {
    /// Room code and secret token, if we are in a room.
    pub fn place(&self) -> Option<(String, protocol::Token)> {
        self.0.place()
    }

    /// Of a whole server, if the player has said it.
    pub fn password(&self, server: &str) -> Option<Password> {
        self.0.password(server)
    }

    /// Our best run of Cut Up in this match, among those that are over.
    pub fn best(&self) -> u32 {
        self.0.best()
    }

    /// The computer drove for some of this match, so it is for no leaderboard.
    pub fn helped(&mut self, yes: bool) {
        self.0.helped = yes;
    }

    /// Only does something for whoever plays alone.
    pub fn pause(&self, on: bool) {
        self.0.pause(on);
    }

    pub fn spikes(&self) {
        self.0.spikes();
    }

    /// None outside multiplayer matches, or when `tick` shows that the menus
    /// have put another world in place of the match's. Every step is still 1/240 s, however
    /// late the frame is, so nothing can pass through traffic.
    pub fn due(&mut self, frame: std::time::Instant, world: &mut sim::World) -> Option<Due> {
        let tick = world.tick;
        if self.1.is_some() || !self.0.owns(tick) {
            return None;
        }
        let clock = self.0.tick(frame)?;
        let target = clock as u32;
        // Whoever only watches has missed nothing that the server wouldn't tell.
        let tick = match () {
            _ if target <= tick + sim::TICK_RATE => tick,
            _ if self.0.watches() => onlook::skip_to(world, target),
            _ if self.0.is_meet() && tick < sim::GO_TICK => onlook::drive_in(world, target),
            _ => tick,
        };
        let steps = target.saturating_sub(tick).min(MAX_STEPS);
        let steered = if self.0.in_play(tick) { steps.min(MAX_STEERED) } else { 0 };
        let part = (clock - f64::from(tick + steps)).clamp(0.0, 1.0) as f32;
        Some(Due { steps, steered, part })
    }

    /// Tells the server whom we have blocked, whenever that changes.
    pub fn shun(&mut self, blocked: &[identity::friends::Code]) {
        self.0.shun(blocked);
    }

    /// Brings the world up to date with what others did. Call before stepping it.
    pub fn settle(&mut self, world: &mut sim::World, events: &mut Vec<sim::Event>) {
        self.0.settle(world, events);
    }

    /// Call after every step of the world.
    pub fn stepped(&mut self, world: &mut sim::World, events: &[sim::Event]) {
        self.0.stepped(world, events);
    }
}

/// Reads the network. Runs before the game moves.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Receive;

pub fn plugin(app: &mut App) {
    app.init_resource::<Session>()
        .init_resource::<Online>()
        .add_message::<Request>()
        .add_plugins((auto::plugin, view::plugin))
        .add_systems(Update, receive.in_set(Receive))
        .add_systems(Last, leave_on_exit);
}

fn receive(
    time: Res<Time<Real>>,
    mut settings: ResMut<Settings>,
    signals: Res<Signals>,
    auto: Res<Auto>,
    mut requests: MessageReader<Request>,
    mut online: ResMut<Online>,
    mut session: ResMut<Session>,
    mut game: ResMut<Game>,
    mut screen: ResMut<NextState<Screen>>,
    shown: Res<State<Screen>>,
    mut ahead: ResMut<crate::scene::Ahead>,
    mut browser: Local<Option<Browser>>,
    mut friends: ResMut<crate::friends::Friends>,
    controls: Option<Res<crate::input::Controls>>,
) {
    let session = &mut *session;
    let flag = |on: bool, bit: u8| if on { bit } else { 0 };
    online.0.signals =
        flag(signals.horn, protocol::HORN) | flag(signals.siren, protocol::SIREN);
    online.0.gaze = controls.map_or((0.0, 0.0), |c| c.gaze(game.world.foot.as_ref()));
    for request in requests.read() {
        // Others would see them come and go otherwise.
        if matches!(request, Request::Create | Request::Open { .. } | Request::Join(_) | Request::Unlock { .. } | Request::Invited { .. })
            && let Some(why) = friends.bypass_change_detection().banned()
        {
            session.error = Some(why.says());
            continue;
        }
        online.0.request(request, &settings, session);
        if let (Request::Knock(password), Some(browser)) = (request, &mut *browser) {
            browser.knock(password.clone(), &mut session.listing);
        }
    }
    online.0.dress(&settings);
    let error = session.error.clone();
    let now = time.last_update().unwrap_or_else(std::time::Instant::now);
    let was = session.status;
    online.0.finishing = game.is_finishing();
    let mut begins = online.0.update(now, session);
    // The one that had to wait, unless it has ended meanwhile or we have left.
    if let Some(meet) = online.1.take().filter(|_| online.0.owns(0)) {
        begins = begins.or(Some(meet));
        session.status = Status::Playing;
    }
    session.arrives = false;
    // The picture would stand still until the place is made. A meet has no countdown, so nobody misses anything by
    // coming a moment later: we drive in like everybody who comes late.
    if let Some(meet) = begins.filter(|s| s.is_meet() && *shown.get() != Screen::Playing).map(|s| s.tidy())
        && (meet.road, meet.mode) != (game.world.road, game.world.mode)
        && !ahead.is_ready(meet.road, meet.mode)
    {
        online.1 = begins.take();
        session.arrives = true;
        session.status = if was == Status::Connecting { was } else { Status::Lobby };
        session.remotes.clear();
        session.runners.clear();
    }
    if let Some(setup) = begins {
        // Nothing else sees that end, and the new round forgets what was earned.
        if let Some(best) = online.0.missed.take() {
            game.settle_up(&mut settings, best);
        }
        game.robber = online.0.robber().unwrap_or(protocol::NOBODY);
        game.begin(setup, online.0.car(), auto.on);
        // Everyone sees the introduction, in step with the server's clock.
        game.line_up(online.0.slot());
        online.0.line_up(&mut game.world);
        // Balls are where they belong now, and some rules are about them.
        let twist = setup.silly.and_then(|s| s.twist(online.0.you()));
        game.world.set_twist(twist);
        game.onlooker = online.0.watches();
        if *shown.get() != Screen::Playing {
            screen.set(Screen::Playing);
        }
    }
    // Until play begins that may still change, once the server has heard which car it is about.
    if session.status == Status::Playing && game.world.is_guided() && game.world.tires() != online.0.tires() {
        let tires = online.0.tires();
        game.world.set_tires(tires);
    }
    // They were heard counting from the very start of the road.
    session.base = 0;
    session.rebase(&game.world);
    if game.world.is_cut_up() {
        let here = game.world.car.s;
        session.remotes.retain(|r| (r.car.s - here).abs() < IN_SIGHT);
    }
    let (road, here) = (game.world.road, game.world.car.s);
    for r in &mut session.remotes {
        r.gone = road.progress(r.car.s);
        (r.car.x, r.car.s) = road.near(r.car.x, r.car.s, here);
        // Where our own shove has already put them.
        let off = game.world.rival_offset(r.id);
        r.solid = off.is_some();
        let (x, s) = off.unwrap_or_default();
        (r.car.x, r.car.s) = (r.car.x + x, r.car.s + s);
    }
    onlook::ride_along(&mut game, session);
    // The list only costs the server something while somebody looks at it.
    if *shown.get() == Screen::Lobby && session.status == Status::Offline && !settings.server.is_empty() {
        // Not the one from before they chose another.
        if browser.as_ref().is_some_and(|b| b.server != settings.server) {
            (*browser, session.listing) = (None, Listing::default());
        }
        let open = || Browser::open(&settings.server, online.0.password(&settings.server));
        browser.get_or_insert_with(open).update(&mut session.listing);
        if matches!(session.listing.gate, Gate::Wrong | Gate::TooMany) {
            online.0.forget_password();
        }
    } else if browser.take().is_some() {
        session.listing = Listing::default();
    }
    if session.status == Status::Playing
        && session.error != error
        // That has a place of its own on the road: see `connection`.
        && !session.reconnecting
        && let Some(error) = &session.error
    {
        game.say(error.clone(), 2.5);
    }
}

fn leave_on_exit(mut exits: MessageReader<AppExit>, mut online: ResMut<Online>) {
    if exits.read().next().is_some() {
        online.0.close();
    }
}
