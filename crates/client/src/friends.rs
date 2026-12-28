//! The game's side of friends: who of them is here, letters, invitations, and the small
//! notices about them. Who is whose friend is up to the letters, see `book`.
//!
//! Nothing here ever waits: `net::Visit` does the talking on a thread of its own.

pub mod book;

use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    path::Path,
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use bevy::{prelude::*, text::FontSize};
use identity::{
    Identity,
    friends::{Code, Letter, tie},
};
use protocol::{At, INVITED_FOR, Invitation, NoWay, Spot, Tie, Way, Wish, Word, clean_name};

use crate::{
    Game,
    audio::UiSound,
    hud::{ACCENT, CREAM, PANEL},
    menu::Menu,
    net::{Errand, Online, Session, Tidings, Visit},
    settings::{Screen, Settings},
    voice::Voice,
};
use book::{Bond, Book, Outcome};

/// Seconds between letters that go out again, in case the last one got lost. The server
/// takes one in five minutes from each player.
const AGAIN: f32 = 330.0;
/// What the server puts up with from one game: at once, and in a second after that.
const WISHES: (f32, f32) = (25.0, 1.0);
/// Whoever was gone for less than this hasn't really left.
const BLINK: Duration = Duration::from_secs(60);
/// Friends who are here when we come are no news.
const ARRIVING: Duration = Duration::from_secs(4);
/// For the answer to an invitation we took.
const PATIENCE: Duration = Duration::from_secs(10);
/// How long a notice stays, and for how long it may wait for a match to end.
const SHOWN_FOR: f32 = 6.0;
const NEWS_FOR: Duration = Duration::from_secs(120);

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// How far the connection is.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Contact {
    /// Nobody needs it.
    #[default]
    Off,
    Looking,
    On,
    /// Why not, in plain words.
    Out(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Invited {
    pub from: Code,
    pub invitation: Invitation,
    until: Instant,
}

/// Something to tell the player, once there is no road to look at.
#[derive(Clone, Debug, PartialEq)]
struct Notice {
    text: String,
    /// Only worth saying while they are here.
    here: Option<Code>,
    /// Or while this invitation can be taken.
    invitation: Option<u32>,
    since: Instant,
}

/// Where a row of the friends page belongs. Those that wait for an answer come first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Invites,
    Wants,
    /// Somebody in the same lobby who is no friend yet.
    Nearby,
    Here,
    Away,
    Asked,
}

/// Somebody on the friends page.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub code: Code,
    pub name: String,
    pub group: Group,
}

#[derive(Resource, Default)]
pub struct Friends {
    /// Missing in automated runs. Then nobody can be asked.
    player: Option<Arc<Identity>>,
    me: Option<Code>,
    book: Book,
    server: Option<String>,
    password: Option<protocol::Password>,
    visit: Option<Visit>,
    pub state: Contact,
    /// The player looked for friends or company, so there is a reason to connect.
    wanted: bool,
    /// It said that there is no use, until the page is opened again.
    closed: bool,
    /// The server's owner banned the player there.
    banned: Option<protocol::Refusal>,
    /// What the ties we showed stand for, and for which version of the book.
    ties: HashMap<Tie, Code>,
    tied: Option<u32>,
    /// Friends the server showed us, by the tie they came with.
    here: HashMap<Tie, (Code, Spot)>,
    left: HashMap<Code, Instant>,
    since: Option<Instant>,
    /// What the server knows of us.
    told: Option<(String, bool, Vec<Tie>)>,
    told_at: Option<At>,
    out: VecDeque<Errand>,
    budget: f32,
    again: f32,
    /// Whose letter goes out again next.
    turn: usize,
    invitations: Vec<Invited>,
    /// Friends we invited, and until when they can come.
    invited: HashMap<Code, Instant>,
    /// The invitation that we said yes to.
    taking: Option<(u32, Instant)>,
    /// The way into a lobby, for the menus to go there.
    way: Option<Way>,
    /// Bad news about the last thing the player did here.
    pub problem: Option<String>,
    /// And good news.
    pub done: Option<String>,
    notices: VecDeque<Notice>,
}

impl Friends {
    pub fn new(folder: Option<&Path>, player: Option<Arc<Identity>>) -> Self {
        let book = folder.map(Book::open).unwrap_or_default();
        let me = player.as_ref().map(|p| p.id().code());
        Self { book, player, me, budget: WISHES.0, ..default() }
    }

    pub fn code(&self) -> Option<Code> {
        self.me
    }

    pub fn bond(&self, code: Code) -> Option<&Bond> {
        self.book.bond(code)
    }

    pub fn is_friend(&self, code: Code) -> bool {
        self.book.is_friend(code)
    }

    pub fn is_blocked(&self, code: Code) -> bool {
        self.book.is_blocked(code)
    }

    /// For the leaderboards.
    pub fn codes(&self) -> Vec<protocol::Who> {
        self.book.people.iter().filter(|(_, p)| matches!(p.bond, Bond::Friend { .. })).map(|(c, _)| c.0).collect()
    }

    pub fn blocked(&self) -> Vec<Entry> {
        let blocked = self.book.people.iter().filter(|(_, p)| p.bond == Bond::Blocked);
        let mut all: Vec<_> = blocked.map(|(c, p)| Entry { code: *c, name: p.name.clone(), group: Group::Away }).collect();
        all.sort_by_key(|e| e.name.to_lowercase());
        all
    }

    /// Where a friend is. None if they aren't here, or don't want it known.
    pub fn spot(&self, code: Code) -> Option<&Spot> {
        self.here.values().find(|h| h.0 == code).map(|h| &h.1)
    }

    pub fn count_here(&self) -> usize {
        self.here.values().map(|h| h.0).collect::<HashSet<_>>().len()
    }

    /// Questions and invitations that wait for the player.
    pub fn count_waiting(&self) -> usize {
        self.invitations.len() + self.book.people.values().filter(|p| matches!(p.bond, Bond::Wants(_))).count()
    }

    pub fn invitation(&self, code: Code) -> Option<&Invited> {
        self.invitations.iter().find(|i| i.from == code)
    }

    /// Our own invitation to them is still good.
    pub fn is_invited(&self, code: Code) -> bool {
        self.invited.contains_key(&code)
    }

    pub fn is_taking(&self) -> bool {
        self.taking.is_some()
    }

    /// Everyone on the page, those that matter most first.
    pub fn entries(&self, session: &Session) -> Vec<Entry> {
        let mut all: BTreeMap<Code, Entry> = BTreeMap::new();
        for (code, person) in &self.book.people {
            let group = match person.bond {
                Bond::Friend { .. } if self.invitation(*code).is_some() => Group::Invites,
                Bond::Friend { .. } if self.spot(*code).is_some() => Group::Here,
                Bond::Friend { .. } => Group::Away,
                Bond::Asked(_) => Group::Asked,
                Bond::Wants(_) => Group::Wants,
                Bond::Declined(..) | Bond::Blocked => continue,
            };
            all.insert(*code, Entry { code: *code, name: person.name.clone(), group });
        }
        for p in session.room.iter().flat_map(|r| r.players.iter().filter(|p| p.id != r.you)) {
            if let Some(code) = p.who.filter(|c| !self.is_blocked(*c) && Some(*c) != self.code()) {
                all.entry(code).or_insert_with(|| Entry { code, name: p.name.clone(), group: Group::Nearby });
            }
        }
        let mut all: Vec<Entry> = all.into_values().collect();
        all.sort_by_cached_key(|e| (e.group, e.name.to_lowercase(), e.code));
        all
    }

    /// What somebody is called, with the tag if another one goes by the same name.
    pub fn is_ambiguous(&self, code: Code, name: &str, session: &Session) -> bool {
        let same = |other: Code, n: &str| other != code && n.to_lowercase() == name.to_lowercase();
        let players = session.room.iter().flat_map(|r| &r.players);
        self.book.people.iter().any(|(c, p)| same(*c, &p.name)) || players.filter_map(|p| Some((p.who?, &p.name))).any(|(c, n)| same(c, n))
    }

    // ------------------------------------------------------ What the player does

    /// Something of the player's depends on friends now, so look for them.
    pub fn want(&mut self) {
        self.wanted = true;
    }

    /// The page was opened.
    pub fn look(&mut self) {
        self.want();
        (self.problem, self.done) = (None, None);
        if self.closed {
            (self.closed, self.visit, self.state) = (false, None, Contact::Off);
        }
    }

    /// Why there is no use in going to a lobby, if so. It asks the server again meanwhile, as that may be over.
    pub fn banned(&mut self) -> Option<protocol::Refusal> {
        let why = self.banned.take()?;
        (self.closed, self.visit, self.state) = (false, None, Contact::Off);
        Some(why)
    }

    fn did(&mut self, result: Result<(), &'static str>, done: &str) -> bool {
        let fine = result.is_ok();
        self.problem = result.err().map(Into::into);
        self.done = fine.then(|| done.into());
        self.book.save();
        fine
    }

    pub fn ask(&mut self, code: Code, name: &str) -> bool {
        if self.player.is_none() {
            return self.did(Err("The key that signs your letters is missing."), "");
        }
        if self.code() == Some(code) {
            return self.did(Err("That is your own code. Give it to a friend."), "");
        }
        let answer = matches!(self.bond(code), Some(Bond::Wants(_)));
        let result = self.book.ask(code, name);
        if result.is_ok() {
            self.write(code);
        }
        self.did(result, if answer { "You are friends now." } else { "Asked. They are your friend once they say yes." })
    }

    pub fn say_yes(&mut self, code: Code) -> bool {
        let result = self.book.say_yes(code);
        if result.is_ok() {
            self.write(code);
        }
        self.did(result, "You are friends now.")
    }

    pub fn say_no(&mut self, code: Code) {
        self.book.say_no(code, now());
        self.did(Ok(()), "They hear nothing of it.");
    }

    /// Ends a friendship, or takes a question back.
    pub fn remove(&mut self, code: Code) {
        self.book.remove(code);
        self.forget(code);
        self.did(Ok(()), "Gone from your list.");
    }

    pub fn block(&mut self, code: Code, name: &str) {
        self.book.block(code, name);
        self.forget(code);
        self.did(Ok(()), "They aren't told.");
    }

    pub fn unblock(&mut self, code: Code) {
        self.book.unblock(code);
        self.did(Ok(()), "Not blocked any more.");
    }

    fn forget(&mut self, code: Code) {
        self.here.retain(|_, h| h.0 != code);
        self.invitations.retain(|i| i.from != code);
        self.invited.remove(&code);
        self.out.push_back(Errand::Wish(Wish::TakeBack(code.0)));
    }

    /// To the lobby we are in.
    pub fn invite(&mut self, code: Code) {
        (self.problem, self.done) = (None, None);
        let tie = self.here.iter().find(|(_, h)| h.0 == code).map(|(tie, _)| *tie);
        match tie {
            Some(tie) => self.out.push_back(Errand::Wish(Wish::Invite(tie))),
            None => self.problem = Some("They aren't here any more.".into()),
        }
    }

    /// Says yes to the invitation of this friend. The way there comes later.
    pub fn accept(&mut self, code: Code) {
        (self.problem, self.done) = (None, None);
        if let Some(number) = self.invitation(code).map(|i| i.invitation.number) {
            self.taking = Some((number, Instant::now()));
            self.out.push_back(Errand::Wish(Wish::Accept(number)));
        }
    }

    /// Where the invitation leads to that the player took, once the server has said so.
    pub fn way(&mut self) -> Option<Way> {
        self.way.take()
    }

    /// For the pretend server: who the player is, and whom they know.
    pub fn pretend(&mut self, player: Arc<Identity>, book: impl FnOnce(&mut Book)) {
        self.me = Some(player.id().code());
        self.player = Some(player);
        book(&mut self.book);
        (self.state, self.since) = (Contact::On, Some(Instant::now()));
    }

    /// What this friend would show.
    pub fn tie_of(&mut self, code: Code) -> Tie {
        self.make_ties();
        self.ties.iter().find(|t| *t.1 == code).map_or([0; 16], |t| *t.0)
    }

    pub fn pretend_word(&mut self, word: Word, settings: &Settings) {
        self.make_ties();
        self.word(word, settings);
    }

    pub fn pretend_errands(&mut self) -> Vec<Wish> {
        self.out.drain(..).filter_map(|e| if let Errand::Wish(wish) = e { Some(wish) } else { None }).collect()
    }

    // -------------------------------------------------------------- Talking

    fn make_ties(&mut self) {
        let Some(me) = self.me.filter(|_| self.tied != Some(self.book.version)) else { return };
        self.tied = Some(self.book.version);
        let friends = self.book.people.iter().filter_map(|(code, p)| match &p.bond {
            Bond::Friend { numbers, .. } => Some((*code, numbers)),
            _ => None,
        });
        self.ties = friends.flat_map(|(code, numbers)| numbers.iter().map(move |n| (tie(me, code, n), code))).collect();
    }

    /// Sends what this person still has to get.
    fn write(&mut self, to: Code) {
        if self.state == Contact::On {
            let letters = self.book.letters().into_iter().filter(|l| l.0 == to);
            self.out.extend(letters.map(|(to, number, yes)| {
                // The name is put in when it goes out.
                Errand::Write(Letter { to, number, yes, at: now(), name: String::new() })
            }));
        }
    }

    fn move_to(&mut self, server: &str) {
        self.server = Some(server.to_owned());
        (self.closed, self.banned) = (false, None);
        self.hang_up();
        self.password = None;
    }

    fn hang_up(&mut self) {
        (self.visit, self.state) = (None, Contact::Off);
        self.lost();
    }

    fn lost(&mut self) {
        self.here.clear();
        self.invitations.clear();
        self.invited.clear();
        self.out.retain(|e| matches!(e, Errand::Wish(Wish::TakeBack(_))));
        (self.told, self.told_at, self.since, self.taking) = (None, None, None, None);
    }

    fn hear(&mut self, tidings: Tidings, settings: &Settings) {
        match tidings {
            Tidings::In => {
                self.lost();
                (self.state, self.since, self.again) = (Contact::On, Some(Instant::now()), AGAIN);
                for code in self.book.letters().into_iter().map(|l| l.0) {
                    self.write(code);
                }
            }
            Tidings::Letter(from, letter) => {
                let name = clean_name(&letter.name);
                match self.book.hear(from, &letter, now()) {
                    Outcome::Wants => self.notify(settings, format!("{name} wants to be friends"), None, None),
                    Outcome::Friends => {
                        self.notify(settings, format!("{name} is your friend now"), None, None);
                    }
                    Outcome::Nothing => {}
                }
                self.write_yes(from);
                self.book.save();
                self.out.push_back(Errand::Wish(Wish::Had { from: from.0, number: letter.number }));
            }
            Tidings::Word(word) => self.word(word, settings),
            Tidings::Lost(why) => {
                self.lost();
                self.state = Contact::Out(why);
            }
            Tidings::Closed(why) => {
                self.lost();
                (self.state, self.closed) = (Contact::Out(why), true);
            }
        }
    }

    /// They asked again, so our yes got lost.
    fn write_yes(&mut self, to: Code) {
        if matches!(self.bond(to), Some(Bond::Friend { owe: Some(_), .. })) {
            self.write(to);
        }
    }

    fn word(&mut self, word: Word, settings: &Settings) {
        match word {
            Word::Here { tie, who, name, place } => {
                // Only the friend whom this tie belongs to.
                let Some(code) = self.ties.get(&tie).copied().filter(|c| c.0 == who) else { return };
                let new = self.spot(code).is_none();
                self.book.met(code, &name);
                self.book.save();
                self.here.insert(tie, (code, place));
                let settled = self.since.is_some_and(|s| s.elapsed() > ARRIVING);
                let blinked = self.left.get(&code).is_some_and(|l| l.elapsed() < BLINK);
                if new && settled && !blinked {
                    self.notify(settings, format!("{name} is here"), Some(code), None);
                }
            }
            Word::Gone(tie) => {
                if let Some((code, _)) = self.here.remove(&tie)
                    && self.spot(code).is_none()
                {
                    self.left.insert(code, Instant::now());
                    self.invited.remove(&code);
                }
            }
            Word::Asked { tie, sent } => {
                let Some(code) = self.ties.get(&tie).copied() else { return };
                if sent {
                    self.invited.insert(code, Instant::now() + Duration::from_secs(INVITED_FOR));
                } else {
                    self.problem = Some("That didn't work. Wait a moment and invite them again.".into());
                }
            }
            Word::Invited(invitation) => {
                let Some(from) = self.ties.get(&invitation.from).copied() else { return };
                let name = self.book.people.get(&from).map_or(String::new(), |p| p.name.clone());
                self.invitations.retain(|i| i.from != from);
                self.notify(settings, format!("{name} invites you to {}", invitation.lobby), None, Some(invitation.number));
                // A little less than the server gives us, as this took a moment to get here.
                let until = Instant::now() + Duration::from_secs(INVITED_FOR - 5);
                self.invitations.push(Invited { from, invitation, until });
            }
            Word::Go { number, way } => {
                if self.taking.take_if(|t| t.0 == number).is_none() {
                    return;
                }
                if way != Err(NoWay::Full) {
                    self.invitations.retain(|i| i.invitation.number != number);
                }
                match way {
                    Ok(way) => self.way = Some(way),
                    Err(why) => self.problem = Some(why.text().into()),
                }
            }
            Word::Banned(why) => self.banned = Some(why),
            Word::Knocked(_) | Word::Met(_) | Word::Letter(_) | Word::Posted(_) | Word::Elsewhere => {}
        }
    }

    fn notify(&mut self, settings: &Settings, text: String, here: Option<Code>, invitation: Option<u32>) {
        if settings.friend_notices {
            if self.notices.len() >= 5 {
                self.notices.pop_front();
            }
            self.notices.push_back(Notice { text, here, invitation, since: Instant::now() });
        }
    }

    /// Whether a notice is still worth reading.
    fn holds(&self, n: &Notice) -> bool {
        let gone = n.here.is_some_and(|c| self.spot(c).is_none() || n.since.elapsed() > NEWS_FOR);
        let over = n.invitation.is_some_and(|i| !self.invitations.iter().any(|x| x.invitation.number == i));
        !gone && !over
    }

    /// Everything the server should know by now, as fast as it may come.
    fn talk(&mut self, name: String, hidden: bool, at: At, dt: f32) {
        self.budget = (self.budget + WISHES.1 * dt).min(WISHES.0);
        if self.state != Contact::On {
            return;
        }
        self.make_ties();
        let mut ties: Vec<Tie> = self.ties.keys().copied().collect();
        ties.sort_unstable();
        let tell = (name.clone(), hidden, ties);
        let mut first = Vec::new();
        if self.told.as_ref() != Some(&tell) && self.budget >= 2.0 {
            first.push(Errand::Wish(Wish::Ties { name: tell.0.clone(), hidden, ties: tell.2.clone() }));
            self.told = Some(tell);
        }
        if self.told_at.as_ref() != Some(&at) && self.budget >= 2.0 {
            first.push(Errand::Wish(Wish::At(at.clone())));
            self.told_at = Some(at);
        }
        self.again -= dt;
        if self.again <= 0.0 {
            self.again = AGAIN;
            let letters = self.book.letters();
            if !letters.is_empty() {
                self.turn = (self.turn + 1) % letters.len();
                self.write(letters[self.turn].0);
            }
        }
        let Some(visit) = &self.visit else { return };
        for errand in first {
            self.budget -= 1.0;
            visit.send(errand);
        }
        while self.budget >= 1.0
            && let Some(errand) = self.out.pop_front()
        {
            self.budget -= 1.0;
            visit.send(match errand {
                Errand::Write(letter) => Errand::Write(Letter { at: now(), name: name.clone(), ..letter }),
                wish => wish,
            });
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, run.after(crate::net::Receive)).add_systems(Last, keep.after(bevy::window::ExitSystems));
}

/// Makes up for a save that failed, every few seconds and when quitting. Costs nothing if there was none.
fn keep(time: Res<Time<Real>>, mut exit: MessageReader<AppExit>, mut friends: ResMut<Friends>, mut wait: Local<f32>) {
    *wait -= time.delta_secs();
    if exit.read().next().is_some() || *wait <= 0.0 {
        *wait = 5.0;
        friends.bypass_change_detection().book.save();
    }
}

/// The part that also runs with the pretend server.
pub fn notices(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (hush.after(crate::net::Receive).after(run).before(crate::menu::drive), show.before(crate::clips::Told)));
}

pub fn run(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    menu: Res<Menu>,
    screen: Res<State<Screen>>,
    session: Res<Session>,
    online: Res<Online>,
    game: Res<Game>,
    mut friends: ResMut<Friends>,
) {
    let f = friends.bypass_change_detection();
    let editing = menu.shows_settings();
    if !editing {
        if f.server.as_ref() != Some(&settings.server) {
            f.move_to(&settings.server);
        }
        let password = online.password(&settings.server);
        if password.is_some() && password != f.password {
            f.hang_up();
            (f.password, f.closed) = (password, false);
        }
    }
    // Whoever plays alone and has no friends says nothing to any server.
    f.wanted |= *screen.get() == Screen::Lobby && !session.alone || session.room.is_some() && !session.alone;
    let people = f.book.people.values().any(|p| matches!(p.bond, Bond::Friend { .. } | Bond::Asked(_)));
    if (f.wanted || people) && !settings.server.is_empty() && f.visit.is_none() && !f.closed && !editing {
        match (&f.server, &f.player) {
            (Some(server), Some(player)) => {
                f.visit = Some(Visit::open(server, player.clone(), f.password.clone()));
                f.state = Contact::Looking;
            }
            (_, None) => f.state = Contact::Out("The key that says who you are is missing.".into()),
            _ => {}
        }
    }
    for tidings in f.visit.as_ref().map_or(vec![], Visit::tidings) {
        f.hear(tidings, &settings);
    }

    let now = Instant::now();
    f.invitations.retain(|i| i.until > now);
    f.invited.retain(|_, until| *until > now);
    if session.room.is_none() {
        f.invited.clear();
    }
    if f.taking.is_some_and(|t| t.1.elapsed() > PATIENCE) {
        f.taking = None;
        f.problem = Some("The server didn't answer. Try again.".into());
    }
    // Where our seat is on another server is nothing for this one.
    let place = online.place().filter(|_| f.server.as_deref() == Some(online.server()));
    let at = match place {
        Some((code, token)) => At::Seat { code, token },
        None if *screen.get() == Screen::Playing && !game.is_watching() => At::Alone,
        None => At::Menu,
    };
    // Nobody hears a name while it is being typed.
    let name = match &f.told {
        Some(told) if editing || menu.typing() == Some(crate::menu::Id::Name) => told.0.clone(),
        _ => clean_name(&settings.player_name),
    };
    f.talk(name, settings.hidden, at, time.delta_secs());
}

/// Nothing is heard or read of those who are blocked or muted, whatever they call themselves.
fn hush(friends: Res<Friends>, settings: Res<Settings>, mut session: ResMut<Session>, mut voice: ResMut<Voice>, mut online: ResMut<Online>) {
    // The server keeps us from them, and them from the lobbies we host.
    online.shun(&friends.blocked().iter().map(|b| b.code).collect::<Vec<_>>());
    let players = || session.room.iter().flat_map(|r| &r.players);
    let numbers = |f: &dyn Fn(Code) -> bool| players().filter(|p| p.who.is_some_and(f)).map(|p| p.id).collect::<Vec<_>>();
    let (blocked, muted) = (numbers(&|c| friends.is_blocked(c)), numbers(&|c| settings.muted.contains(&c)));
    if blocked != voice.silenced {
        voice.silenced = blocked;
    }
    if muted != voice.muted {
        voice.muted = muted;
    }
    let quiet = players().filter(|p| voice.silenced.contains(&p.id) || voice.tuned(p.id).muted);
    let quiet: Vec<(u8, String)> = quiet.map(|p| (p.id, p.name.clone())).collect();
    let unwanted = |l: &crate::net::Said| quiet.iter().any(|b| b.0 == l.from && b.1 == l.name);
    if session.chat.iter().any(unwanted) {
        session.chat.retain(|l| !unwanted(l));
    }
}

// ----------------------------------------------------------------- Notices

/// Where news of a friend is told, one at a time.
#[derive(Component)]
pub struct Strip;
#[derive(Component)]
struct Words;

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        Strip,
        Visibility::Hidden,
        GlobalZIndex(5),
        Node {
            position_type: PositionType::Absolute,
            right: px(28),
            top: px(20),
            max_width: px(760),
            padding: UiRect::axes(px(18), px(6)),
            border: UiRect::right(px(6)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(PANEL.with_alpha(1.0)),
        BorderColor::all(ACCENT),
        children![(
            Words,
            Text::new(""),
            TextFont { font: assets.load("embedded://zoomer/fonts/Kanit-MediumItalic.ttf").into(), font_size: FontSize::Px(24.0), ..default() },
            TextLayout::no_wrap(),
            TextColor(CREAM),
        )],
    ));
}

/// One after the other, and only in the menus: never over the road.
fn show(
    menu: Res<Menu>,
    settings: Res<Settings>,
    time: Res<Time<Real>>,
    mut friends: ResMut<Friends>,
    strip: Single<(&mut Visibility, &mut Node), With<Strip>>,
    unlocked: Query<(), With<crate::feats::Unlocked>>,
    mut words: Single<&mut Text, With<Words>>,
    mut sounds: MessageWriter<UiSound>,
    mut now: Local<Option<(Notice, f32)>>,
) {
    let friends = friends.bypass_change_detection();
    if !settings.friend_notices {
        friends.notices.clear();
        *now = None;
    }
    let on = menu.open;
    if let Some((_, left)) = &mut *now {
        *left -= time.delta_secs();
    }
    // An invitation that was taken needs no more words.
    if now.as_ref().is_some_and(|(n, left)| !on || *left <= 0.0 || !friends.holds(n)) {
        *now = None;
    }
    while on
        && now.is_none()
        // That is in the same corner, and gone in a moment.
        && unlocked.is_empty()
        && let Some(notice) = friends.notices.pop_front()
    {
        if friends.holds(&notice) {
            words.0.clone_from(&notice.text);
            *now = Some((notice, SHOWN_FOR));
            sounds.write(UiSound::Move);
        }
    }
    let (mut seen, mut node) = strip.into_inner();
    seen.set_if_neq(if now.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    // The name of the game is at the top of the main menu.
    let (top, bottom) = if menu.is_home() { (Val::Auto, px(24)) } else { (px(20), Val::Auto) };
    if node.top != top {
        (node.top, node.bottom) = (top, bottom);
    }
}
