//! Blackjack at the table of the casino: where everybody sits, the cards and chips, what the player can do, and what it
//! brings. The server shuffles and decides, see `protocol::cards`. Here each game pays and takes its own player's points.

use std::{collections::HashMap, time::{SystemTime, UNIX_EPOCH}};

use bevy::{app::AppExit, camera::visibility::RenderLayers, light::NotShadowCaster, window::{ExitSystems, PrimaryWindow}};
use protocol::{cards::{CHAIRS, Card, Choice, LEAST, MOST, Moment, STEP, Settled, Stage, Table, Wish, natural, total}, poker, slots};
use sim::{Act, Phase, TICK_RATE, casino::{POKER_STOOLS, STOOLS, TABLE}};

use super::{characters, glass, holdem, moods::Moods, reels, room::{self, HEIGHT}, *};
use crate::{
    audio::{Play as Sound, UiSound, casino as sounds},
    binds::{Action, Labels, Names},
    clips::Told,
    hud::{ACCENT, CREAM as WORDS, DIM, EMPTY, PANEL, PINK},
    input::{Controls, Device, pad},
    menu::{Menu, ui::{El, Fonts, Spot, bold, column, line, medium, panel, spring}},
    net::{Request, Session, Status},
    prompts::{self, Way, mark},
    scene::{Draw, Eye, Look},
    settings::{self, Settings},
    signs::disk,
};

/// For whoever has nothing left, once in so many seconds.
const GIFT: u32 = 300;
const AGAIN: u64 = 20 * 3600;

/// What everybody reads while the host closes the meet and somebody still plays.
pub const CLOSES: &str = "The meet closes after the hands at the tables";

/// Where the machines begin, after the stools of both tables.
const MACHINES: usize = CHAIRS + poker::SEATS;
const DOLLAH: usize = MACHINES + casino::DOLLAH;

/// What the game remembers about the player's evenings. It is kept in the settings, like the points themselves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Evening {
    /// When the house last gave them something, in seconds since 1970.
    gift: u64,
}

impl Evening {
    /// The gift is in the middle. Around it was what they had lost, when there was still a limit for that.
    pub fn to_text(self) -> String {
        format!("0 {} 0", self.gift)
    }

    pub fn from_text(text: &str) -> Self {
        Self { gift: text.split_whitespace().nth(1).and_then(|w| w.parse().ok()).unwrap_or(0) }
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Pays, or takes.
fn settle(settings: &mut Settings, paid: i32) {
    settings.style_points = settings.style_points.saturating_add_signed(paid);
}

/// How hands ended that the player didn't see end.
pub fn ended(hands: &[i32]) -> String {
    let what = if hands.len() > 1 { format!("Your last {} hands", hands.len()) } else { "Your hand".into() };
    let sum: i32 = hands.iter().sum();
    let points = crate::finale::thousands(sum.unsigned_abs());
    match sum {
        0 => format!("{what} ended even"),
        1.. => format!("{what} brought {points} points"),
        _ => format!("{what} cost {points} points"),
    }
}

/// The house helps whoever can't pay for a single hand. Whether it would now.
fn gives(settings: &Settings, now: u64) -> bool {
    settings.style_points < u32::from(LEAST) && now >= settings.evening.gift.saturating_add(AGAIN)
}

fn gift(settings: &mut Settings, now: u64) -> bool {
    let gives = gives(settings, now);
    if gives {
        settings.style_points += GIFT;
        settings.evening.gift = now;
    }
    gives
}

/// With how much the player would sit down at poker, or why they can't.
fn brings(settings: &Settings, now: u64) -> Result<u32, String> {
    let points = settings.style_points;
    let given = if gives(settings, now) { GIFT } else { 0 };
    holdem::brings(points + given).ok_or_else(|| format!("Poker takes {} points, and you have {points}", holdem::TAKES))
}

/// Seconds from one pull to the next. The server counts from when it hears of one, so a little is left over.
const PULL: f32 = slots::TURN as f32 / TICK_RATE as f32 + 0.05;
/// For how long everybody hears what Dollah has to say about where he lies, before he can be hit again.
const SAYS: f32 = 1.6;
/// How long the buttons rest after a choice if the table doesn't change, how long somebody has to say once more that they
/// want to get up, and how long it says why they had to.
const RESTS: f32 = 2.0;
const SURE: f32 = 4.0;
const TELLS: f32 = 6.0;

/// What the player is doing at the table.
#[derive(Resource, Default)]
pub struct Playing {
    /// The stool, those of poker after the others.
    chair: Option<usize>,
    /// The same as the server has it.
    stool: Option<usize>,
    /// They got up while their cards are still on the table.
    up: bool,
    /// How much longer another press gets them up although they fold with that.
    sure: f32,
    /// The connection was gone in the last frame.
    lost: bool,
    /// Why they no longer sit there, although they didn't get up, or how a hand ended that they didn't see, and how long ago
    /// that was.
    out: String,
    out_age: f32,
    bet: u16,
    pick: usize,
    /// The list of what beats what lies beside the cards.
    pub ranks: bool,
    /// How far the camera has come over, 0..1, and from right above.
    near: f32,
    above: bool,
    /// The rounds that have been paid, of those that either table still knows about, and of those from the last meets. Then
    /// what lies on the table in this one.
    paid: [Vec<u32>; 2],
    closed: Vec<u32>,
    open: Option<i32>,
    /// The most that they can still lose of what they put down, by what this game has asked for itself. So no server can take
    /// more, whatever it says.
    risk: u32,
    /// The host closes the meet, which they have been told.
    closes: bool,
    /// The last pull at the machine, how long ago it was, and what it brings once the reels have stopped.
    pull: Option<u32>,
    spun: f32,
    due: Option<u32>,
    won: Option<u32>,
    /// Since when that is counted up, in seconds.
    counted: f32,
    /// The pull that was taken from the points and whose bunker or driveway was not paid yet, if it leads to one. Then that
    /// one as it was last told: which pull, and how many stakes.
    owes: Option<u32>,
    bonus: Option<(u32, u32)>,
    /// The bunker and Dollah as they were last told, and for how long.
    sand: Option<slots::Bunker>,
    sand_age: f32,
    roll: Option<slots::Roll>,
    roll_age: f32,
    /// What the dealer said, and how long ago.
    said: String,
    age: f32,
    /// What it was said about.
    about: Option<(u32, Stage, usize)>,
    /// Seconds until the next wish, so that the answer to the last one is there, and what the last choice was about.
    wait: f32,
    asked: Option<Moment>,
    /// The hand that the choice was last put on the usual one for.
    fresh: Option<Moment>,
    held: [bool; 4],
    /// The button under the mouse, where the mouse was, and for how long one of those for the bet is held.
    over: Option<u8>,
    mouse: Vec2,
    pressed: f32,
}

impl Playing {
    /// The trap that would be dug up, or the club.
    pub fn picks(&self) -> usize {
        self.pick.min(2)
    }

    pub fn sits(&self) -> bool {
        self.chair.is_some()
    }

    /// The left and the right end of the machine that the player sits at.
    pub fn sides(&self) -> Option<[Vec3; 2]> {
        Some(reels::sides(self.chair?.checked_sub(MACHINES)?))
    }

    /// Whether Dollah lies there and can be hit.
    pub fn may_hit(&self) -> bool {
        self.roll.is_some_and(|r| r.hits < slots::HITS && if r.hits == 0 { self.spun > reels::ROLLED_UP } else { self.roll_age > reels::ROLLING + SAYS })
    }

    /// Counts what this wish can cost, once it is sent, with the hand it is about. If the server refuses it, that is too much,
    /// and nobody loses anything by it.
    pub fn puts_down(&mut self, wish: &Request, table: Option<&Table>, you: u8) {
        match wish {
            // Another press may ask for less while the first is under way.
            Request::Poker(poker::Wish::Sit(_, all)) => self.risk = self.risk.max(*all),
            Request::Table(Wish::Bet(points)) => self.risk = self.risk.max(u32::from(*points)),
            Request::Table(Wish::Play(Choice::Double | Choice::Split, _)) => self.risk += table.and_then(|t| t.asks(you)).map_or(0, |h| u32::from(h.stake)),
            Request::Slots(slots::Wish::Pull) => self.risk += slots::STAKE,
            _ => {}
        }
    }

    /// Pays, or takes, but never more than was put down.
    fn pay(&mut self, settings: &mut Settings, paid: i32) {
        let paid = paid.max(-(self.risk.min(i32::MAX as u32) as i32));
        self.risk = self.risk.saturating_add_signed(paid);
        settle(settings, paid);
    }

    /// Where the server has them, if it is known, and whether the connection is gone. Returns the stool that they have to get
    /// up from once more: that they did may have been lost with the connection, and hearing it twice changes nothing.
    fn seated(&mut self, stool: Option<usize>, lost: bool) -> Option<usize> {
        let back = std::mem::replace(&mut self.lost, lost) && !lost;
        self.up &= stool.is_some();
        self.stool = stool;
        self.chair = stool.filter(|_| !self.up);
        stool.filter(|_| back && self.up)
    }

    /// What the hands brought or took that a table has written down since it was last asked, also those that ended while the
    /// connection was gone.
    fn news(&mut self, which: usize, last: &[(u8, Settled)], you: u8) -> Vec<Settled> {
        let mine = || last.iter().filter(move |l| l.0 == you).map(|l| l.1);
        let new = mine().filter(|h| !self.paid[which].contains(&h.round)).collect();
        if !mine().map(|h| h.round).eq(self.paid[which].iter().copied()) {
            self.paid[which] = mine().map(|h| h.round).collect();
        }
        new
    }

    /// The same for what the server says about the meets before this one, less what was paid at the table.
    fn news_after(&mut self, settled: &[Settled]) -> Vec<Settled> {
        let paid = |round: &u32| self.paid.iter().flatten().chain(&self.closed).any(|p| p == round);
        let new = settled.iter().filter(|h| !paid(&h.round)).copied().collect();
        if !settled.is_empty() && !settled.iter().map(|h| h.round).eq(self.closed.iter().copied()) {
            self.closed = settled.iter().map(|h| h.round).collect();
        }
        new
    }

    /// Says how these hands ended, after anything else that they have just been told.
    fn tell(&mut self, hands: &[i32]) {
        if hands.is_empty() {
            return;
        }
        let first = if self.out_age == 0.0 && !self.out.is_empty() { format!("{}. ", self.out) } else { String::new() };
        (self.out, self.out_age) = (first + &ended(hands), 0.0);
    }

    /// Takes and pays for the machine as it stands now, each pull and each bonus once. `None` is for whoever got up, and
    /// for the end of the meet or of the session: they get what they were last told. While the line is only lost the room
    /// stays as it was, and so does the play.
    fn at_machine(&mut self, play: Option<&slots::Play>, settings: &mut Settings, dt: f32) {
        let before = (self.spun, self.roll_age);
        self.spun += dt;
        self.counted += dt;
        if let Some(play) = play.filter(|p| self.pull != Some(p.pull)) {
            // The number at the machine when somebody sits down is of nobody's pull.
            if self.pull.replace(play.pull).is_some() {
                if let Some(due) = self.due.take() {
                    self.pay(settings, due as i32);
                }
                self.said.clear();
                self.pay(settings, -(slots::STAKE as i32));
                self.owes = Some(play.pull);
                (self.due, self.won, self.spun) = (Some(slots::pays(play.machine.into(), play.stops) * slots::STAKE), None, 0.0);
            }
        }
        if (self.spun > reels::SEEN || play.is_none()) && let Some(due) = self.due.take() {
            self.pay(settings, due as i32);
            (self.won, self.counted) = (Some(due), self.spun - reels::SEEN);
            // The bunker and the driveway have their own words.
            let line = play.filter(|p| p.bonus().is_none()).and_then(|p| characters::remark(p.machine.into(), p.pull, p.stops, due / slots::STAKE));
            if let Some(line) = line {
                (self.said, self.age) = (line.into(), 0.0);
            }
        }
        // What it brought is paid once it closes, also if nobody saw that. Whoever gets up before has what they were last told.
        let ended = play.and_then(|p| p.last).or(self.bonus.filter(|_| play.is_none()));
        if let Some((pull, stakes)) = ended && self.owes.take_if(|p| *p == pull).is_some() {
            self.pay(settings, (stakes * slots::STAKE) as i32);
            // His sign has begun with it when he stopped. The bunker has shown all of it before.
            (self.won, self.counted) = (Some(stakes * slots::STAKE), if self.roll.is_some() { self.roll_age - reels::ROLLING } else { 60.0 });
        }
        self.bonus = play.and_then(|p| Some((p.pull, p.bonus()?)));
        let (sand, roll) = (play.and_then(|p| p.bunker), play.and_then(|p| p.roll));
        self.sand_age += dt;
        self.roll_age += dt;
        // More time to decide is no news: whoever has the line back gets that.
        if sand.map(reels::dug) != self.sand.map(reels::dug) {
            if sand.is_some_and(|s| s.picked.is_none()) {
                self.pick = 1;
            }
            self.sand_age = 0.0;
        }
        self.sand = sand;
        // What he says to it, once everybody has seen where he is.
        if let Some((roll, pull)) = self.roll.zip(self.pull) {
            let seen = if roll.hits == 0 { before.0 < reels::SEEN && self.spun >= reels::SEEN } else { before.1 < reels::ROLLING && self.roll_age >= reels::ROLLING };
            if seen {
                (self.said, self.age) = (characters::says(pull, &roll).into(), 0.0);
            }
        }
        if roll.map(|r| r.hits) != self.roll.map(|r| r.hits) {
            // Every hit begins with a putt.
            (self.roll_age, self.pick) = (0.0, 0);
        }
        self.roll = roll;
        if play.is_none() {
            (self.pull, self.won) = (None, None);
        }
    }
}

/// To get up from this stool.
fn rise(stool: usize) -> Request {
    match stool {
        0..CHAIRS => Request::Table(Wish::Rise),
        MACHINES.. => Request::Slots(slots::Wish::Rise),
        _ => Request::Poker(poker::Wish::Rise),
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins((holdem::plugin, reels::plugin, moods::plugin))
        .init_resource::<Playing>()
        .init_resource::<reels::Won>()
        .add_systems(Update, (deal, labels, board, cues).after(Draw).in_set(Told))
        .add_systems(Last, quit.after(ExitSystems).before(settings::save));
}

/// Whoever closes the game in the middle of something still pays for it, and gets what they have already won.
fn quit(mut exit: MessageReader<AppExit>, session: Res<Session>, mut settings: ResMut<Settings>, mut me: ResMut<Playing>) {
    if exit.read().next().is_none() {
        return;
    }
    // As everywhere else, a broken line costs nothing.
    let stake = me.open.take().filter(|_| !session.reconnecting).map(|stake| -stake);
    let due = me.due.take().map(|due| due as i32);
    let owes = me.owes.take();
    let bonus = me.bonus.take().filter(|b| owes == Some(b.0)).map(|b| (b.1 * slots::STAKE) as i32);
    for paid in [stake, due, bonus].into_iter().flatten() {
        me.pay(&mut settings, paid);
    }
}

/// The table, for whoever is in the casino.
pub fn table<'a>(game: &Game, session: &'a Session) -> Option<&'a Table> {
    let here = game.world.road == Road::Casino && session.status == Status::Playing;
    session.room.as_ref().filter(|_| here)?.table.as_ref()
}

/// Whether the player has a place at any table or machine, also if they have got up and the hand isn't over yet.
fn has_place(game: &Game, session: &Session) -> bool {
    let Some(you) = session.room.as_ref().map(|r| r.you) else { return false };
    table(game, session).is_some_and(|t| t.chair_of(you).is_some())
        || holdem::table(game, session).is_some_and(|t| t.seat_of(you).is_some())
        || reels::plays(game, session).iter().any(|p| p.player == you)
}

/// Whether the host closes the meet, so that no more hands begin.
pub fn closes(session: &Session) -> bool {
    session.status == Status::Playing && session.room.as_ref().is_some_and(|r| r.closes)
}

/// The stool that the player stands in front of, whoever sits there.
fn stool_near(game: &Game, session: &Session) -> Option<usize> {
    let w = &game.world;
    let foot = w.foot.filter(|f| f.act == Act::Free && w.at_hand().is_none() && w.phase == Phase::Playing)?;
    if w.road != Road::Casino || session.status != Status::Playing || session.watching || has_place(game, session) {
        return None;
    }
    casino::stool(foot.x, foot.s).or_else(|| Some(MACHINES + casino::machine_at(foot.x, foot.s)?))
}

/// The one that they could sit down on now.
fn free_stool(game: &Game, session: &Session, settings: &Settings) -> Option<usize> {
    let chair = stool_near(game, session).filter(|chair| settings.cards && (*chair >= MACHINES || !closes(session)))?;
    let taken = match chair {
        0..CHAIRS => table(game, session).is_some_and(|t| t.chairs[chair].is_some()),
        MACHINES.. => reels::plays(game, session).iter().any(|p| usize::from(p.machine) == chair - MACHINES),
        // Whoever plays for the house gets up for people, but not with cards in their hand.
        _ => holdem::table(game, session).is_some_and(|t| !t.is_free(chair - CHAIRS)),
    };
    (!taken).then_some(chair)
}

/// What the walker beside a stool is told: how to sit down, or why they can't.
pub fn prompt(game: &Game, session: &Session, settings: &Settings, names: Names) -> Option<String> {
    let near = stool_near(game, session)?;
    if !settings.cards {
        return Some("Games are off in Settings".into());
    }
    if near < MACHINES && closes(session) {
        return Some(CLOSES.into());
    }
    let what = match free_stool(game, session, settings) {
        Some(0..CHAIRS) => "Sit down for blackjack",
        Some(DOLLAH) => "Play Top Dollah",
        Some(MACHINES..) => "Play the slots",
        Some(_) => match brings(settings, now()) {
            Ok(_) => "Sit down for poker",
            Err(why) => return Some(why),
        },
        None => return holdem::busy(holdem::table(game, session)?, near.checked_sub(CHAIRS)?, session),
    };
    Some(format!("{} {what}", names.hint(Action::Door)))
}

/// Something one can do with a hand.
pub struct Offer<T> {
    pub name: String,
    /// What it costs, or why it can't be had.
    pub note: String,
    pub what: T,
    pub can: bool,
}

/// What one can do about a hand.
fn options(table: &Table, me: u8, most: u32) -> [Offer<Choice>; 4] {
    let mine = table.chair_of(me).and_then(|c| table.chairs[c].as_ref());
    let hand = table.asks(me);
    let stake = hand.map_or(0, |h| u32::from(h.stake));
    let pays = mine.map_or(0, |c| u32::from(c.stake())) + stake <= most;
    let then = table.moment(me);
    let first = hand.is_some_and(|h| h.cards.len() == 2);
    [("Hit", Choice::Hit), ("Stand", Choice::Stand), ("Double", Choice::Double), ("Split", Choice::Split)].map(|(name, what)| {
        let allowed = then.is_some_and(|then| table.allows(me, Wish::Play(what, then)));
        let more = matches!(what, Choice::Double | Choice::Split);
        let note = match what {
            _ if hand.is_none() => String::new(),
            Choice::Hit => "Another card".into(),
            Choice::Stand => "Keep these".into(),
            _ if allowed && !pays => "Too few points".into(),
            Choice::Double if allowed => format!("+{stake}, one card"),
            Choice::Split if allowed => format!("+{stake}, two hands"),
            Choice::Split if mine.is_some_and(|c| c.hands.len() > 1) => "Only once".into(),
            Choice::Split if first => "Needs a pair".into(),
            _ => "First two cards only".into(),
        };
        Offer { name: name.into(), note, what, can: allowed && (pays || !more) }
    })
}

/// Reads what the player wants. Runs between the controls and the rules, and takes the controls from the walker.
pub fn play(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    (game, session): (Res<Game>, Res<Session>),
    mut settings: ResMut<Settings>,
    mut c: ResMut<Controls>,
    mut me: ResMut<Playing>,
    mut requests: MessageWriter<Request>,
    mut sounds: MessageWriter<UiSound>,
    (mouse, window, buttons): (Res<ButtonInput<MouseButton>>, Query<&Window, With<PrimaryWindow>>, Query<(&Spot, &ComputedNode, &UiGlobalTransform)>),
) {
    let dt = time.delta_secs().min(0.1);
    let now = now();
    let you = session.room.as_ref().map_or(u8::MAX, |r| r.you);
    let (table, poker) = (table(&game, &session), holdem::table(&game, &session));
    (me.wait, me.age) = ((me.wait - dt).max(0.0), me.age + dt);
    (me.sure, me.out_age) = ((me.sure - dt).max(0.0), me.out_age + dt);
    let play = reels::plays(&game, &session).iter().find(|p| p.player == you);
    let stool = table.and_then(|t| t.chair_of(you)).or_else(|| Some(CHAIRS + poker?.seat_of(you)?)).or_else(|| Some(MACHINES + usize::from(play?.machine)));
    const GONE: &str = "Your seat was given up while the connection was gone";
    // Not if the meet is over, which everybody is told anyway.
    let goes_on = game.world.road == Road::Casino && session.status == Status::Playing && session.room.is_some();
    if me.stool == Some(DOLLAH) && stool.is_none() && !me.up && goes_on {
        let why = if me.lost { GONE } else { "Nobody pulled for a while, so Dollah is free again" };
        (me.out, me.out_age) = (why.into(), 0.0);
    }
    if let Some(old) = me.stool.filter(|old| stool.is_none() && !me.up && *old < MACHINES && if *old < CHAIRS { table.is_some() } else { poker.is_some() }) {
        // Nobody asked them, so at least they are told.
        let why = if me.lost {
            GONE
        } else if old >= CHAIRS && settings.on_table < poker::BIG {
            "You're out of chips. Sit down again to bring some more"
        } else {
            "You let two turns go by, so your seat is free again"
        };
        (me.out, me.out_age) = (why.into(), 0.0);
    }
    let sat = me.sits();
    if let Some(stool) = me.seated(stool, session.reconnecting) {
        requests.write(rise(stool));
    }
    if me.sits() && !sat {
        me.out.clear();
    }
    // The table has answered, so there is something new to choose.
    if me.asked.is_some() && me.asked != table.and_then(|t| t.moment(you)).or_else(|| poker.and_then(|t| t.moment(t.seat_of(you)?))) {
        (me.asked, me.wait) = (None, 0.0);
    }
    let fresh = table.and_then(|t| t.moment(you));
    if fresh != me.fresh {
        // Whoever only presses the button doesn't ask for a card on seventeen and more, unless an ace saves them.
        let much = table.and_then(|t| t.asks(you)).is_some_and(|h| matches!(total(&h.cards), (17.., false) | (19.., true)));
        (me.fresh, me.pick) = (fresh, if much { 1 } else { 0 });
    }
    let step = dt / 0.45;
    me.near = (me.near + if me.sits() { step } else { -step }).clamp(0.0, 1.0);
    let ways: [bool; 4] = std::array::from_fn(|i| {
        c.wheel.buttons.contains(&(::wheel::D_PAD + i)) || c.wheel.buttons.contains(&[pad::UP, pad::RIGHT, pad::DOWN, pad::LEFT][i])
    });
    c.sits = me.sits() && !game.hands_off;
    let newly = |i: usize| ways[i] && !me.held[i];
    let (pad_left, pad_right) = (newly(3), newly(1));
    me.held = ways;
    // Money first, whatever else is going on.
    me.at_machine(play, &mut settings, dt);
    let mut missed = Vec::new();
    // The host has closed the meet, and the server says how the hands ended. The lobby says it as well.
    for hand in session.room.as_ref().map_or(Vec::new(), |r| me.news_after(&r.settled)) {
        me.pay(&mut settings, hand.paid);
        if session.status == Status::Playing || session.arrives {
            missed.push(hand.paid);
        }
    }
    // The hand that whoever sits there sees in front of them. Any other changes their points without a sign of it.
    let seen = match me.chair {
        Some(0..CHAIRS) => table.filter(|t| t.stage == Stage::Paid).map(|t| (0, t.round)),
        _ => poker.filter(|t| me.sits() && t.stage == poker::Stage::Over).map(|t| (1, t.round)),
    };
    for (which, last) in [table.map(|t| &t.last), poker.map(|t| &t.last)].into_iter().enumerate() {
        for hand in last.map_or(Vec::new(), |last| me.news(which, last, you)) {
            me.pay(&mut settings, hand.paid);
            if seen != Some((which, hand.round)) {
                missed.push(hand.paid);
            }
        }
    }
    // Whoever sits somewhere reads it there for as long as it takes.
    let closes = closes(&session);
    if closes && !std::mem::replace(&mut me.closes, closes) && !me.sits() {
        (me.out, me.out_age) = (CLOSES.into(), 0.0);
    }
    me.closes = closes;
    me.tell(&missed);
    let mut down = 0u32;
    if let Some((t, chair)) = table.and_then(|t| Some((t, t.chairs[t.chair_of(you)?].as_ref()?))) {
        me.open = None;
        if t.stage != Stage::Paid {
            me.open = (!chair.hands.is_empty()).then(|| chair.stake().into());
            down = chair.stake().max(chair.bet).into();
        }
    } else if let Some((t, seat)) = poker.and_then(|t| Some((t, t.seats[t.seat_of(you)?].as_ref()?))) {
        me.open = None;
        if t.stage != poker::Stage::Over {
            me.open = seat.plays.then_some(seat.put as i32);
            down = seat.put;
        }
        // What is in front of whoever gets up goes with them.
        if !me.up {
            down += seat.stack;
        }
    } else if let Some(stake) = me.open.take() {
        // Whoever walks out of the casino in the middle of a hand leaves the chips there. A broken line costs nothing.
        if session.room.is_none() && session.error.is_none() {
            me.pay(&mut settings, -stake);
        }
    }
    if session.room.is_none() {
        me.risk = 0;
    }
    // The shop can't have what lies here.
    if settings.on_table != down {
        settings.on_table = down;
    }
    if game.hands_off {
        return;
    }
    if !me.sits() {
        if c.newly(Action::Door) && me.wait == 0.0 && let Some(chair) = free_stool(&game, &session, &settings) {
            c.drive.door = false;
            let wish = match chair {
                0..CHAIRS => Some(Request::Table(Wish::Sit(chair as u8))),
                MACHINES.. => Some(Request::Slots(slots::Wish::Sit((chair - MACHINES) as u8))),
                _ => brings(&settings, now).ok().map(|all| Request::Poker(poker::Wish::Sit((chair - CHAIRS) as u8, all))),
            };
            let Some(wish) = wish else {
                // What it says beside the stool is why.
                sounds.write(UiSound::Back);
                me.wait = 0.5;
                return;
            };
            if gift(&mut settings, now) {
                (me.said, me.age) = (format!("{GIFT} points from the house. Try to make them last two hands."), 0.0);
            } else if chair >= MACHINES {
                me.said.clear();
            } else {
                (me.said, me.age) = ("Welcome to the table. You're in on the next deal.".into(), 0.0);
            }
            me.puts_down(&wish, table, you);
            requests.write(wish);
            sounds.write(UiSound::Confirm);
            (me.wait, me.pick) = (0.5, 0);
        }
        return;
    }
    // Whoever sits doesn't walk.
    c.drive = sim::Input::default();
    // A number that picks an emote is no move.
    if c.picking || c.holds(Action::Emote) && keys.any_just_pressed(DIGITS) {
        return;
    }
    if c.newly(Action::Camera) {
        me.above = !me.above;
    }
    // The mouse chooses by pointing, but only while it moves, so that it leaves the keys alone.
    let at = window.iter().next().and_then(|w| w.physical_cursor_position()).filter(|_| !mouse.pressed(MouseButton::Right));
    let area = |node: &ComputedNode, at: &UiGlobalTransform| Rect::from_center_size(at.translation, node.size);
    me.over = at.and_then(|p| buttons.iter().find_map(|(spot, node, at)| if let Spot::Button(which) = spot { area(node, at).contains(p).then_some(*which) } else { None }));
    if at.is_some_and(|p| p != me.mouse) && let Some(which) = me.over.filter(|w| *w < LESS) && usize::from(which) != me.pick {
        me.pick = which.into();
        sounds.write(UiSound::Move);
    }
    me.mouse = at.unwrap_or(me.mouse);
    let clicked = me.over.filter(|_| c.click);
    // Held down, those for the bet go on.
    me.pressed = if mouse.pressed(MouseButton::Left) && matches!(me.over, Some(LESS | MORE)) { me.pressed + dt } else { 0.0 };
    let goes_on = me.pressed > 0.4 && (me.pressed / 0.09) as u32 != ((me.pressed - dt) / 0.09) as u32;
    let turns = me.over.filter(|_| clicked.is_some() || goes_on);
    if (c.newly(Action::Door) || clicked == Some(RISE)) && me.wait == 0.0 {
        let folds = poker.zip(me.chair.and_then(|c| c.checked_sub(CHAIRS))).is_some_and(|(t, at)| at < poker::SEATS && holdem::folds(t, at));
        if folds && me.sure == 0.0 {
            (me.said, me.age, me.sure) = ("Standing up folds. Once more if you mean it.".into(), 0.0, SURE);
            sounds.write(UiSound::Move);
            return;
        }
        me.sure = 0.0;
        requests.write(rise(me.chair.unwrap_or_default()));
        me.up = true;
        sounds.write(UiSound::Back);
        me.wait = 0.5;
        return;
    }
    let left = c.newly(Action::Left) || c.newly(Action::GearDown) || keys.just_pressed(KeyCode::ArrowLeft) || pad_left || turns == Some(LESS);
    let right = c.newly(Action::Right) || c.newly(Action::GearUp) || keys.just_pressed(KeyCode::ArrowRight) || pad_right || turns == Some(MORE);
    let by = i32::from(right) - i32::from(left);
    // Enter opens the chat.
    let clicked = clicked.filter(|w| *w < LESS).map(usize::from);
    let takes = c.confirm || keys.just_pressed(KeyCode::Space);
    if me.chair >= Some(MACHINES) {
        if let Some(roll) = me.roll {
            if me.may_hit() && let Some(club) = choose(&mut me, &[true; 2], by, takes, clicked, &keys, &mut sounds).filter(|_| me.wait == 0.0) {
                requests.write(Request::Slots(if club == 0 { slots::Wish::Putt(roll.hits) } else { slots::Wish::Drive(roll.hits) }));
                (me.wait, me.pick) = (0.5, club);
            }
            return;
        }
        if let Some(sand) = me.sand {
            if sand.picked.is_none() && me.spun > reels::SEEN + 0.6 && let Some(trap) = choose(&mut me, &[true; 3], by, takes, clicked, &keys, &mut sounds).filter(|_| me.wait == 0.0) {
                requests.write(Request::Slots(slots::Wish::Dig(trap as u8)));
                (me.wait, me.pick) = (0.5, trap);
            }
            return;
        }
        if (takes || clicked.is_some()) && me.wait == 0.0 && me.due.is_none() && me.spun > PULL && settings.style_points >= slots::STAKE {
            let wish = Request::Slots(slots::Wish::Pull);
            me.puts_down(&wish, table, you);
            requests.write(wish);
            me.wait = 0.5;
        }
        return;
    }
    if let Some((t, seat)) = poker.zip(me.chair.and_then(|c| c.checked_sub(CHAIRS))) {
        if c.newly(Action::Card) || me.over == Some(RANKS) && c.click {
            me.ranks = !me.ranks;
            sounds.write(UiSound::Move);
        }
        if t.turn() != Some(seat) {
            me.pick = 0;
            return;
        }
        let all = holdem::options(t, seat);
        if let Some(i) = choose(&mut me, &all.iter().map(|o| o.can).collect::<Vec<_>>(), by, takes, clicked, &keys, &mut sounds).filter(|_| me.wait == 0.0) && let Some(then) = t.moment(seat) {
            requests.write(Request::Poker(poker::Wish::Play(all[i].what, then)));
            sounds.write(UiSound::Confirm);
            (me.asked, me.wait, me.pick) = (Some(then), RESTS, 0);
        }
        return;
    }
    let Some(t) = table else { return };
    let most = settings.style_points;
    let wish = match t.stage {
        Stage::Bets if me.chair.and_then(|i| t.chairs[i].as_ref()).is_some_and(|c| c.bet == 0) => {
            let top = (most.min(MOST.into()) as u16) / STEP * STEP;
            let was = me.bet;
            me.bet = (i32::from(me.bet) + by * i32::from(STEP)).clamp(LEAST.into(), top.max(LEAST).into()) as u16;
            if me.bet != was && by != 0 {
                sounds.write(UiSound::Move);
            }
            ((takes || clicked.is_some()) && u32::from(me.bet) <= most).then_some(Wish::Bet(me.bet))
        }
        Stage::Turn { .. } if t.asks(you).is_some() => {
            let all = options(t, you, most);
            choose(&mut me, &all.each_ref().map(|o| o.can), by, takes, clicked, &keys, &mut sounds).and_then(|i| Some(Wish::Play(all[i].what, t.moment(you)?)))
        }
        _ => None,
    };
    if let Some(wish) = wish.filter(|_| me.wait == 0.0) {
        // Every hand begins with the usual question.
        me.asked = if let Wish::Play(_, then) = wish { Some(then) } else { None };
        let wish = Request::Table(wish);
        me.puts_down(&wish, table, you);
        requests.write(wish);
        sounds.write(UiSound::Confirm);
        (me.wait, me.pick) = (if me.asked.is_some() { RESTS } else { 0.35 }, 0);
    }
}

/// For the choices in their order.
const DIGITS: [KeyCode; 5] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5];

/// Moves the choice over what can be had now, and says what was chosen.
fn choose(me: &mut Playing, can: &[bool], by: i32, takes: bool, clicked: Option<usize>, keys: &ButtonInput<KeyCode>, sounds: &mut MessageWriter<UiSound>) -> Option<usize> {
    let count = can.len() as i32;
    if !can.get(me.pick).is_some_and(|c| *c) {
        me.pick = 0;
    }
    if by != 0 {
        let next = (1..count).map(|k| (me.pick as i32 + by * k).rem_euclid(count) as usize).find(|i| can[*i]);
        me.pick = next.unwrap_or(me.pick);
        sounds.write(UiSound::Move);
    }
    let quick = clicked.or(DIGITS.iter().position(|k| keys.just_pressed(*k))).filter(|i| can.get(*i) == Some(&true));
    quick.or(takes.then_some(me.pick))
}

// ---------------------------------------------------------------- Where people sit

/// Towards a table from a stool, and the turn of whoever looks that way.
pub fn facing_table((x, s): (f32, f32), table: Vec3) -> (Vec3, f32) {
    let way = (table.with_y(0.0) - v(x, 0.0, -s)).normalize();
    (way, (-way.x).atan2(-way.z))
}

/// The same for blackjack.
fn inwards(chair: usize) -> (Vec3, f32) {
    facing_table(STOOLS[chair], v(TABLE.x, 0.0, -TABLE.s - 0.35))
}

/// Any stool: where it is, how high, and the middle of the cloth in front of it.
fn stool(chair: usize) -> ((f32, f32), f32, Vec3) {
    match chair {
        0..CHAIRS => (STOOLS[chair], 0.70, v(TABLE.x, HEIGHT, -TABLE.s - 0.35)),
        MACHINES.. => (reels::stool(chair - MACHINES), 0.62, reels::place(chair - MACHINES).translation),
        _ => (POKER_STOOLS[chair - CHAIRS], 0.66, holdem::middle()),
    }
}

/// Where somebody sits, if they do, how high, and on which stool. `None` is the player.
pub fn seat_of(game: &Game, session: &Session, me: &Playing, who: Option<u8>) -> Option<(Transform, f32, usize)> {
    let there = |id: u8| table(game, session).and_then(|t| t.chair_of(id)).or_else(|| Some(CHAIRS + holdem::table(game, session)?.seat_of(id)?))
        .or_else(|| Some(MACHINES + usize::from(reels::plays(game, session).iter().find(|p| p.player == id)?.machine)));
    let chair = match who {
        None => me.chair,
        Some(id) => there(id),
    }?;
    let ((x, s), high, middle) = stool(chair);
    Some((Transform::from_xyz(x, 0.0, -s).with_rotation(Quat::from_rotation_y(facing_table((x, s), middle).1)), high, chair))
}

/// On a stool, with both hands at the edge of the table.
pub fn sitting(frame: &rig::Frame, t: f32, stool: f32) -> rig::Pose {
    let mut pose = rig::Pose::default();
    let hips = frame.thigh + frame.shin + rig::ANKLE;
    pose.hips.y = stool + 0.10 - hips;
    for side in [-1.0, 1.0] {
        pose.leg(side, 1.25, 0.16, 1.15);
        pose.reach(frame, side, v(side * 0.21, hips + 0.21, -0.40 + (t * 1.3 + side).sin() * 0.006));
    }
    pose.turn(rig::Joint::Torso, Quat::from_rotation_x(-0.10 + (t * 1.7).sin() * 0.008));
    pose.turn(rig::Joint::Head, Quat::from_rotation_x(-0.14) * Quat::from_rotation_y((t * 0.35).sin() * 0.22));
    pose
}

/// The camera of whoever sits: it comes over from behind the walker. Also whether their own body is out of the way.
pub fn eyes(me: &Playing, behind: Transform, glance: Vec2) -> Option<Transform> {
    if me.near <= 0.0 {
        return None;
    }
    let chair = me.chair?;
    let ((x, s), _, middle) = stool(chair);
    let (way, _) = facing_table((x, s), middle);
    let felt = if chair < CHAIRS { v(TABLE.x, HEIGHT, -TABLE.s) } else { middle };
    let there = if chair >= MACHINES {
        let at = reels::place(chair - MACHINES);
        // His is half as large again.
        let (eye, to) = if chair == DOLLAH { (v(0.0, 1.66, 1.78), v(0.0, 1.57, -0.10)) } else { (v(0.0, 1.62, 1.80), v(0.0, 1.53, -0.2)) };
        let aim = Transform::from_translation(at * eye).looking_at(at * to, Vec3::Y);
        let look = Quat::from_rotation_y(-glance.x.clamp(-0.8, 0.8)) * aim.rotation * Quat::from_rotation_x(glance.y.clamp(-0.3, 0.3));
        aim.with_rotation(look)
    } else if me.above {
        // From behind the player, so that their cards are at the bottom.
        let from = if chair < CHAIRS { v(0.0, 2.35, 0.75) } else { v(0.0, 2.35, -way.z.signum() * 0.75) };
        Transform::from_translation(felt + from).looking_at(felt + v(0.0, 0.0, 0.16 * from.z), Vec3::Y)
    } else if chair >= CHAIRS {
        let eye = v(x, 1.98, -s) - way * 0.55;
        let aim = Transform::from_translation(eye).looking_at(felt - way * 0.50, Vec3::Y);
        let look = Quat::from_rotation_y(-glance.x.clamp(-0.8, 0.8)) * aim.rotation * Quat::from_rotation_x(glance.y.clamp(-0.3, 0.4));
        aim.with_rotation(look)
    } else {
        let eye = v(x, 1.74, -s) - way * 0.42;
        let aim = Transform::from_translation(eye).looking_at(felt + v(x * 0.18, 0.12, -0.10), Vec3::Y);
        let look = Quat::from_rotation_y(-glance.x.clamp(-0.6, 0.6)) * aim.rotation * Quat::from_rotation_x(glance.y.clamp(-0.3, 0.3));
        aim.with_rotation(look)
    };
    let t = me.near * me.near * (3.0 - 2.0 * me.near);
    Some(Transform { translation: behind.translation.lerp(there.translation, t), rotation: behind.rotation.slerp(there.rotation, t), scale: Vec3::ONE })
}

/// They see with their own eyes, so there is no body to look at.
pub fn hides(me: &Playing) -> bool {
    me.sits() && me.near > 0.45 && (!me.above || me.chair >= Some(MACHINES))
}

// ------------------------------------------------------------------- Cards and chips

const WIDE: f32 = 0.150;
const LONG: f32 = 0.210;
const INK: Rgb = 0x23202E;
const SUN: Rgb = 0xC9502E;

/// In front of whoever looks along -z at it, upright, with its lower edge at the bottom.
fn suit(m: &mut Shape, which: usize, at: Vec3, size: f32) {
    let color = if matches!(which, 1 | 2) { SUN } else { INK };
    let p = |x: f32, y: f32| at + v(x, y, 0.0) * size;
    match which {
        1 => {
            disk(m, p(-0.25, 0.20), size * 0.29, color);
            disk(m, p(0.25, 0.20), size * 0.29, color);
            m.tri(p(-0.51, 0.08), p(0.0, -0.55), p(0.51, 0.08), color);
        }
        2 => _ = m.quad(p(0.0, -0.58), p(0.42, 0.0), p(0.0, 0.58), p(-0.42, 0.0), color),
        0 => {
            disk(m, p(-0.24, -0.12), size * 0.27, color);
            disk(m, p(0.24, -0.12), size * 0.27, color);
            m.tri(p(-0.49, 0.0), p(0.49, 0.0), p(0.0, 0.58), color);
            m.tri(p(-0.18, -0.55), p(0.18, -0.55), p(0.0, 0.0), color);
        }
        _ => {
            for (x, y) in [(-0.27, -0.10), (0.27, -0.10), (0.0, 0.27)] {
                disk(m, p(x, y), size * 0.26, color);
            }
            m.tri(p(-0.18, -0.55), p(0.18, -0.55), p(0.0, 0.15), color);
        }
    }
}

/// A card on its back, or with its back up, for whoever looks along -z. It has both sides, for when it is turned over.
fn card(which: Option<Card>) -> Shape {
    let mut m = side(which);
    if which.is_some() {
        m.add(&side(None), Transform::from_xyz(0.0, 0.0, -0.0008).with_rotation(Quat::from_rotation_y(PI)));
    }
    m
}

fn side(which: Option<Card>) -> Shape {
    let mut m = Shape::new();
    m.glowing();
    let round = Corner::Round(0.016);
    signs::sheet(&mut m, Vec3::ZERO, (WIDE + 0.006, LONG + 0.006), round, 0xB8A88C);
    signs::sheet(&mut m, Vec3::Z * 0.0012, (WIDE, LONG), round, 0xFFF8E8);
    let top = 0.0028;
    match which {
        Some(card) => {
            let color = if matches!(card.suit(), 1 | 2) { SUN } else { INK };
            write(&mut m, Face::Slab, card.name(), v(-0.036, 0.055, top), 0.082, 0.070, color);
            suit(&mut m, card.suit(), v(0.045, 0.058, top), 0.040);
            suit(&mut m, card.suit(), v(0.0, -0.038, top), 0.105);
        }
        None => {
            signs::sheet(&mut m, Vec3::Z * top, (WIDE - 0.018, LONG - 0.018), Corner::Round(0.010), PALM);
            for i in 0..3 {
                for k in 0..4 {
                    let c = v((i as f32 - 1.0) * 0.042, (k as f32 - 1.5) * 0.045, top + 0.0012);
                    m.quad(c - Vec3::Y * 0.019, c + Vec3::X * 0.016, c + Vec3::Y * 0.019, c - Vec3::X * 0.016, GOLD);
                }
            }
        }
    }
    m
}

/// So many points in chips, on as few stacks as it takes.
fn chips(points: u32) -> Shape {
    let mut m = Shape::new();
    let mut left = points;
    let mut row = 0;
    for (worth, color) in [(5_000, 0x8E44AD), (1_000, NIGHT), (500, GOLD), (100, CLAY), (50, 0x35809A), (25, 0x5E8A5C)] {
        let count = left / worth;
        left %= worth;
        if count > 0 {
            let x = row as f32 * 0.088;
            for i in 0..count {
                let y = i as f32 * 0.017;
                let off = v(x + (rand(i as i32, 3) - 0.5) * 0.006, y, (rand(i as i32, 4) - 0.5) * 0.006);
                m.lathe(off, &[(0.040, 0.0), (0.040, 0.0145), (0.027, 0.0150), (0.027, 0.0155), (0.0, 0.0155)], 16, |k| if k < 1 || k > 2 { color } else { CREAM });
                for k in 0..6 {
                    let a = k as f32 / 6.0 * TAU;
                    m.cube(off + v(a.cos() * 0.0385, 0.0073, a.sin() * 0.0385), v(0.009, 0.0135, 0.009), CREAM);
                }
            }
            row += 1;
        }
    }
    m
}

/// The button.
fn button() -> Shape {
    let mut m = Shape::new();
    m.lathe(Vec3::ZERO, &[(0.055, 0.0), (0.055, 0.016), (0.0, 0.018)], 18, |_| CREAM);
    let mut word = Shape::new();
    write(&mut word, Face::Slab, "D", Vec3::ZERO, 0.075, 0.08, INK);
    m.add(&word, Transform::from_xyz(0.0, 0.021, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)));
    m
}

/// Whose it is (the dealer is 4, poker begins at 10), of which hand, and which one. Chips are from 100 on.
pub type Key = (u8, u8, u8);
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum What {
    Card(Option<Card2>),
    Chips(u32),
    /// Whoever has it dealt, if there weren't the house for that.
    Button,
}

/// Something that lies on a table, where it comes from and after how many seconds.
#[derive(Clone, Copy)]
pub struct Lie {
    pub key: Key,
    pub what: What,
    pub to: Transform,
    pub from: Transform,
    pub wait: f32,
}

/// `Card` can't be a key, and does not have to know that somebody would like it to be one.
pub type Card2 = u8;

/// Something on its way over the felt.
#[derive(Component)]
struct Slides {
    from: Transform,
    to: Transform,
    /// Seconds until it sets out, and since then.
    wait: f32,
    age: f32,
    /// How high it goes over the cloth, and whether it is gone once it is there.
    high: f32,
    leaves: bool,
    /// What it sounds like when it does, once.
    sound: Option<fn() -> crate::audio::shots::Shot>,
}

const DEALER: u8 = 4;

/// Everything that lies on the table of blackjack, and where.
fn lies(t: &Table) -> Vec<(Key, What, Transform)> {
    let mut all = Vec::new();
    let felt = HEIGHT + 0.032;
    let flat = Quat::from_rotation_x(-FRAC_PI_2);
    for (i, chair) in t.chairs.iter().enumerate() {
        let Some(chair) = chair else { continue };
        let (x, s) = STOOLS[i];
        let spot = room::bet_place(x, s).with_y(felt);
        let (way, turn) = inwards(i);
        let right = v(-way.z, 0.0, way.x);
        let around = Quat::from_rotation_y(turn);
        let count = chair.hands.len();
        for (h, hand) in chair.hands.iter().enumerate() {
            // Two hands lie side by side.
            let aside = if count > 1 { (h as f32 - 0.5) * 0.30 } else { 0.0 };
            let base = spot + way * 0.25 + right * (aside - 0.03 * (hand.cards.len().min(6) as f32 - 1.0));
            for (k, card) in hand.cards.iter().enumerate() {
                let at = base + right * (k as f32 * 0.062) + way * (k as f32 * 0.020) + Vec3::Y * (k as f32 * 0.005);
                all.push(((i as u8, h as u8, k as u8), What::Card(Some(card.0)), Transform::from_translation(at).with_rotation(around * flat)));
            }
            let at = spot + right * aside;
            all.push(((i as u8, h as u8, 100), What::Chips(hand.stake.into()), Transform::from_translation(at).with_rotation(around)));
        }
        if chair.hands.is_empty() && chair.bet > 0 {
            all.push(((i as u8, 0, 100), What::Chips(chair.bet.into()), Transform::from_translation(spot).with_rotation(around)));
        }
        if t.stage == Stage::Paid && chair.paid > 0 {
            all.push(((i as u8, 0, 101), What::Chips(chair.paid.unsigned_abs().into()), Transform::from_translation(spot - right * 0.12 - way * 0.06).with_rotation(around)));
        }
    }
    let hidden = t.hidden.then_some(None);
    let cards = t.dealer.iter().map(|c| Some(c.0)).chain(hidden);
    for (k, card) in cards.enumerate() {
        let at = v(TABLE.x - 0.12 + k as f32 * 0.165, felt + k as f32 * 0.0012, -TABLE.s - 0.27);
        all.push(((DEALER, 0, k as u8), What::Card(card), Transform::from_translation(at).with_rotation(flat)));
    }
    if t.stage == Stage::Paid {
        // What was lost goes to the house.
        all.retain(|(key, what, _)| {
            let chair = t.chairs.get(usize::from(key.0)).and_then(Option::as_ref);
            !(matches!(what, What::Chips(_)) && key.2 == 100 && chair.is_some_and(|c| c.paid < 0))
        });
    }
    all
}

/// Lays out what the server says lies there. New things come from the dealer.
fn deal(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (game, session, look, moods): (Res<Game>, Res<Session>, Option<Res<Look>>, Res<Moods>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut shapes: Local<HashMap<What, Handle<Mesh>>>,
    mut there: Local<HashMap<Key, (What, Entity)>>,
    mut moving: Query<(Entity, &mut Transform, &mut Slides)>,
    (mut plays, eye): (MessageWriter<Sound>, Single<&Transform, (With<Eye>, Without<Slides>)>),
) {
    let Some(look) = look else { return };
    let t = table(&game, &session);
    let first = t.is_some_and(|t| t.stage == Stage::Deal);
    let shoe = Transform::from_xyz(TABLE.x + 1.02, HEIGHT + 0.08, -TABLE.s - 0.22).with_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    let tray = Transform::from_xyz(TABLE.x, HEIGHT + 0.10, -TABLE.s - 0.50);
    let mut all: Vec<Lie> = t.map(lies).unwrap_or_default().into_iter().map(|(key, what, to)| {
        let (from, wait) = match what {
            // One after the other, the dealer last.
            What::Card(_) if first => (shoe, (f32::from(key.2) * 5.0 + f32::from(key.0)) * 0.15),
            What::Card(_) => (shoe, 0.0),
            _ if key.2 == 101 => (tray, 0.2),
            _ => (Transform { translation: to.translation + Vec3::Y * 0.12, ..to }, 0.0),
        };
        Lie { key, what, to, from, wait }
    }).collect();
    if let Some(t) = holdem::table(&game, &session) {
        let room = session.room.as_ref();
        all.extend(holdem::lies(t, room.and_then(|r| t.seat_of(r.you)), room.and_then(|r| r.hole)));
    }
    // Cards that somebody turns over, with how they lay.
    let mut turned: Vec<(Key, Transform)> = Vec::new();
    let paid = t.filter(|t| t.stage == Stage::Paid);
    let bets = holdem::table(&game, &session).is_some_and(|t| !matches!(t.stage, poker::Stage::Empty));
    there.retain(|key, (what, entity)| {
        let now = all.iter().find(|l| l.key == *key);
        let stays = now.is_some_and(|l| l.what == *what);
        if !stays && *what == What::Card(None) && now.is_some() && let Ok((_, place, _)) = moving.get(*entity) {
            turned.push((*key, *place));
        }
        // What was lost goes to the house, and what was bet into the pot.
        let lost = key.2 == 100 && paid.and_then(|t| t.chairs.get(usize::from(key.0))?.as_ref()).is_some_and(|c| c.paid < 0);
        let to = match key.0 { _ if now.is_some() => None, 0..DEALER if lost => Some(tray), 10..20 if key.2 == 101 && bets => Some(Transform::from_translation(holdem::pot())), _ => None };
        if let Some(to) = to && let Ok((_, place, mut slides)) = moving.get_mut(*entity) {
            *slides = Slides { from: *place, to, wait: 0.0, age: 0.0, high: 0.05, leaves: true, sound: None };
            return false;
        }
        if !stays && let Ok(mut it) = commands.get_entity(*entity) {
            it.despawn();
        }
        stays
    });
    // There is a pile for every number of points, so those that nobody has now go.
    shapes.retain(|what, _| !matches!(what, What::Chips(_)) || all.iter().any(|l| l.what == *what));
    for Lie { key, what, to, mut from, mut wait } in all {
        if let Some((_, entity)) = there.get(&key) {
            if let Ok((_, _, mut slides)) = moving.get_mut(*entity) && slides.to != to {
                // They make room for another one.
                slides.from = if slides.age > 0.3 { slides.to } else { slides.from };
                (slides.to, slides.age, slides.wait) = (to, 0.0, 0.0);
            }
            continue;
        }
        // It lay with its back up, so that is how it begins.
        let turns = turned.iter().find(|t| t.0 == key).map(|t| t.1);
        if let Some(lay) = turns {
            (from, wait) = (Transform { rotation: lay.rotation * Quat::from_rotation_y(-PI * 0.99), ..lay }, 0.0);
        }
        let high = if turns.is_some() { 0.13 } else { 0.05 };
        let mesh = shapes.entry(what).or_insert_with(|| {
            let shape = match what {
                What::Card(which) => card(which.map(Card)),
                What::Chips(points) => chips(points),
                What::Button => button(),
            };
            let shape = if let What::Card(_) = what { shape } else { lit_here(&shape) };
            meshes.add(shape.build())
        });
        let entity = commands
            .spawn((Mesh3d(mesh.clone()), MeshMaterial3d(look.ink.clone()), from.with_scale(if turns.is_some() { Vec3::ONE } else { Vec3::splat(0.001) }), Slides { from, to, wait, age: 0.0, high, leaves: false, sound: Some(if let What::Card(_) = what { sounds::card } else { sounds::chips }) }, NotShadowCaster, RenderLayers::layer(0)))
            .id();
        there.insert(key, (what, entity));
    }
    let dt = time.delta_secs().min(0.05);
    for (entity, mut place, mut it) in &mut moving {
        if it.wait > 0.0 {
            it.wait -= dt;
            continue;
        }
        if let Some(sound) = it.sound.take() {
            plays.write(Sound(reels::near(sound(), it.to.translation, &eye)));
        }
        it.age += dt;
        if it.leaves && it.age > 0.40 {
            commands.entity(entity).despawn();
            continue;
        }
        // What is turned over takes a little longer.
        let t = (it.age / if it.high > 0.1 { 0.55 } else { 0.32 }).min(1.0);
        let t = 1.0 - (1.0 - t).powi(3);
        let hop = Vec3::Y * (t * PI).sin() * it.high;
        let now = Transform { translation: it.from.translation.lerp(it.to.translation, t) + hop, rotation: it.from.rotation.slerp(it.to.rotation, t), scale: Vec3::ONE };
        if *place != now {
            *place = now;
        }
    }
    // Whoever peeks at their cards lifts the edge that is closer to them.
    for (seat, lifts) in (0..poker::SEATS).map(|seat| (seat, moods.lifts(seat))).filter(|s| s.1 > 0.0) {
        let (way, _) = facing_table(POKER_STOOLS[seat], holdem::middle());
        let stool = v(POKER_STOOLS[seat].0, holdem::CLOTH, -POKER_STOOLS[seat].1);
        let up = Quat::from_axis_angle(v(-way.z, 0.0, way.x), -0.62 * lifts);
        for k in 0..2 {
            let Some((What::Card(None), entity)) = there.get(&(10 + seat as u8, 0, k)) else { continue };
            if let Ok((_, mut place, it)) = moving.get_mut(*entity) && it.age > 0.32 {
                *place = Transform::from_translation(stool + way * 1.10).with_rotation(up) * Transform::from_translation(-stool - way * 1.10) * it.to;
            }
        }
    }
}

/// As the lamp over the table shows it.
fn lit_here(shape: &Shape) -> Shape {
    let mut there = Shape::new();
    let at = Transform::from_xyz(TABLE.x, HEIGHT, -TABLE.s);
    there.add(shape, at);
    let mut back = Shape::new();
    back.add(&room::lamplight(&there), Transform::from_translation(-at.translation));
    back
}

// ------------------------------------------------------------------------- Words

/// What a hand is worth, over it.
#[derive(Component)]
struct Worth(usize);

/// Dealer, and two hands for everybody. Then everybody at the other table.
const HANDS: usize = 1 + 2 * CHAIRS;
/// And over the machines.
const ALL: usize = HANDS + poker::SEATS;
const LABELS: usize = ALL + protocol::MAX_PLAYERS;

fn worth(cards: &[Card], split: bool) -> String {
    match total(cards) {
        _ if natural(cards) && !split => "BLACKJACK".into(),
        (sum, _) if sum > 21 => format!("{sum}  BUST"),
        (sum, true) if sum < 21 => format!("{} / {sum}", sum - 10),
        (sum, _) => format!("{sum}"),
    }
}

/// The same in words.
fn holds(cards: &[Card], split: bool) -> String {
    match total(cards) {
        _ if natural(cards) && !split => "blackjack".into(),
        (sum, _) if sum > 21 => format!("{sum}, too many"),
        (sum, true) if sum < 21 => format!("{} or {sum}", sum - 10),
        (sum, _) => format!("{sum}"),
    }
}

/// Which point of a label is where it belongs: the middle of its lower edge.
const ABOVE: Vec2 = vec2(0.5, 1.0);

fn labels(
    mut commands: Commands,
    (game, session, menu, me, won): (Res<Game>, Res<Session>, Res<Menu>, Res<Playing>, Res<reels::Won>),
    (fonts, scale): (Res<Fonts>, Res<UiScale>),
    camera: Single<(&Camera, &Transform), With<Eye>>,
    mut all: Query<(&Worth, &mut Node, &ComputedNode, &mut Visibility, &Children, &mut BackgroundColor)>,
    mut texts: Query<(&mut Text, &mut TextColor)>,
    mut made: Local<bool>,
) {
    let shows = !menu.open && game.world.foot.is_some_and(|f| f.s > casino::FRONT);
    let table = table(&game, &session).filter(|_| shows);
    let poker = holdem::table(&game, &session).filter(|_| shows);
    if table.is_none() && poker.is_none() && won.all.is_empty() && !*made {
        return;
    }
    if !*made {
        *made = true;
        for i in 0..LABELS {
            let node = Node { position_type: PositionType::Absolute, padding: UiRect::axes(px(9), px(1)), ..default() };
            let paper = El::new(node).fill(PANEL).kids([bold(" ", 21.0, WORDS)]).spawn(&mut commands, &fonts, None, 0.0);
            commands.entity(paper).insert((Worth(i), Visibility::Hidden));
        }
        return;
    }
    let (camera, eye) = *camera;
    let view = GlobalTransform::from(*eye);
    let cards = table.map(lies).unwrap_or_default();
    let on_screen = |at: Vec3| Some(camera.world_to_viewport(&view, at).ok()? / scale.0);
    // Where the cards of a hand are in the picture.
    let covers = |chair: usize, hand: usize| {
        let mine = cards.iter().filter(|(key, ..)| (key.0, key.1) == (chair as u8, hand as u8) && key.2 < 100);
        let corners = mine.flat_map(|(.., t)| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| t.transform_point(v(x * WIDE, y * LONG, 0.0) * 0.5)));
        corners.map(on_screen).collect::<Option<Vec<Vec2>>>().and_then(|all| all.into_iter().map(|p| Rect::from_corners(p, p)).reduce(|a, b| a.union(b)))
    };
    for (label, mut node, size, mut visible, kids, mut paper) in &mut all {
        let seat = label.0.checked_sub(HANDS);
        let theirs = seat.zip(poker).filter(|(at, _)| me.chair != Some(CHAIRS + at)).and_then(|(at, t)| {
            let (text, on) = holdem::label(t, at, &session)?;
            Some((text, on_screen(holdem::over(at))?, ABOVE, on))
        });
        let pays = label.0.checked_sub(ALL).and_then(|i| won.all.get(i)).filter(|(p, _)| shows && me.chair != Some(MACHINES + usize::from(p.machine)));
        let pays = pays.and_then(|(play, points)| Some((format!("+{}", crate::finale::thousands(*points)), on_screen(reels::over(play))?, ABOVE, true)));
        let it = table.filter(|_| seat.is_none()).and_then(|t| {
            // Whoever plays reads their own and the dealer's on the sheet, but has to know which of two hands is which.
            let plays = me.chair.filter(|c| *c < CHAIRS);
            if label.0 == 0 && plays.is_some() || label.0 > 0 && plays == Some((label.0 - 1) / 2) && t.chairs[(label.0 - 1) / 2].as_ref().is_some_and(|c| c.hands.len() < 2) {
                return None;
            }
            if label.0 == 0 {
                let shows = !t.dealer.is_empty() && t.stage != Stage::Deal;
                let at = v(TABLE.x, HEIGHT + 0.10, -TABLE.s - 0.42);
                return shows.then_some((worth(&t.dealer, t.hidden), on_screen(at)?, ABOVE, false));
            }
            let (chair, hand) = ((label.0 - 1) / 2, (label.0 - 1) % 2);
            let who = t.chairs[chair].as_ref()?;
            let it = who.hands.get(hand).filter(|_| t.stage != Stage::Deal)?;
            // Never over the cards. Our own two have them outside, as the cards of the dealer are behind.
            let area = covers(chair, hand)?;
            let (spot, from) = match (plays == Some(chair), hand) {
                (true, 0) => (vec2(area.min.x - 4.0, area.center().y), vec2(1.0, 0.5)),
                (true, _) => (vec2(area.max.x + 4.0, area.center().y), vec2(0.0, 0.5)),
                _ => (vec2(area.center().x, area.min.y - 2.0), ABOVE),
            };
            let mut text = worth(&it.cards, who.hands.len() > 1);
            if t.stage == Stage::Paid && hand == 0 {
                text += &match who.paid { 0 => "   PUSH".into(), p => format!("   {p:+}") };
            }
            Some((text, spot, from, t.stage == Stage::Turn { chair: chair as u8, hand: hand as u8 }))
        });
        let middle = if seat.is_some() { holdem::middle() } else { v(TABLE.x, HEIGHT, -TABLE.s) };
        let near = pays.is_some() || eye.translation.distance(middle) < 7.0;
        let Some((text, spot, from, on)) = it.or(theirs).or(pays).filter(|_| near) else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        visible.set_if_neq(Visibility::Inherited);
        paper.set_if_neq(BackgroundColor(if on { ACCENT } else { PANEL }));
        for kid in kids.iter() {
            if let Ok((mut now, mut ink)) = texts.get_mut(kid) {
                ink.set_if_neq(TextColor(if on { Color::BLACK } else { WORDS }));
                if now.0 != text {
                    now.0.clone_from(&text);
                }
            }
        }
        let size = size.size() * size.inverse_scale_factor();
        let (left, top) = (px((spot.x - size.x * from.x).round()), px((spot.y - size.y * from.y).round()));
        if (node.left, node.top) != (left, top) {
            (node.left, node.top) = (left, top);
        }
    }
}

/// What the dealer thinks of it.
fn remark(t: &Table, you: u8) -> Option<&'static str> {
    let mine = t.chair_of(you).and_then(|c| t.chairs[c].as_ref())?;
    let pick = |all: &[&'static str]| all[(t.round as usize).wrapping_mul(7).wrapping_add(t.dealer.len()) % all.len()];
    let bust = mine.hands.iter().any(|h| h.is_bust());
    Some(match t.stage {
        Stage::Deal => match mine.bet {
            MOST => "Max bet on the felt. Somebody won a race.",
            LEAST => pick(&["Minimum bet. Conservative. Sensible. Boring.", "Cards are out. Keep both hands on the felt."]),
            _ => pick(&["Cards are out. Keep both hands on the felt.", "Fresh cards. Same bad habits."]),
        },
        Stage::Turn { .. } if t.asks(you).is_some_and(|h| h.cards.len() == 2) => match t.asks(you).map_or(0, |h| h.total()) {
            16 => "Sixteen. You drive like this too?",
            12 => "Twelve. I respect the surrender.",
            _ => return None,
        },
        Stage::Dealer if bust => pick(&["Over twenty-one. Straight into the water.", "Bust. That one sliced into the parking lot."]),
        Stage::Paid if mine.hands.is_empty() => return None,
        Stage::Paid => match (mine.paid, total(&t.dealer).0) {
            (1.., _) if mine.hands.len() == 1 && natural(&mine.hands[0].cards) => pick(&["That's twenty-one. Even a blind putter finds the cup.", "Natural blackjack. Don't spend it all on spoilers."]),
            (1.., 22..) => pick(&["Dealer busts. Enjoy it, the wind rarely blows your way.", "Too many for the house. I'll call it a mulligan."]),
            (1.., _) => pick(&["You win. I will be telling nobody.", "Yours. The valet still can't find your keys."]),
            (0, _) => pick(&["Push. All that drama to end up at par.", "Tie hand. Nobody buys anybody dinner."]),
            (_, 21) if natural(&t.dealer) => "Blackjack for the house. Condolences to your paint job.",
            (_, 20) => "Dealer shows twenty. Tough lie.",
            _ if bust => return None,
            _ => pick(&["House wins. The fountain won't pay for itself.", "Close. Close pays nothing here."]),
        },
        _ => return None,
    })
}

/// What one should hear without looking: that it is their turn, that they have won or lost, and the last seconds.
fn cues((game, session, me): (Res<Game>, Res<Session>, Res<Playing>), mut was: Local<(bool, bool, u32)>, mut plays: MessageWriter<Sound>) {
    let you = session.room.as_ref().map_or(u8::MAX, |r| r.you);
    let seat = me.chair.and_then(|c| c.checked_sub(CHAIRS)).filter(|at| *at < poker::SEATS);
    let cards = table(&game, &session).filter(|_| me.chair < Some(CHAIRS) && me.sits());
    let (turn, over, until) = if let Some(t) = cards {
        let mine = t.chair_of(you).and_then(|c| t.chairs[c].as_ref()).filter(|c| t.stage == Stage::Paid && !c.hands.is_empty());
        (t.asks(you).is_some(), mine.map(|c| i32::from(c.paid)), t.until)
    } else if let Some((t, at)) = holdem::table(&game, &session).zip(seat) {
        let mine = t.seats[at].filter(|s| t.stage == poker::Stage::Over && s.plays && s.did != poker::Did::Fold);
        (t.turn() == Some(at), mine.map(|s| s.paid), t.until)
    } else {
        *was = default();
        return;
    };
    let left = seconds(until, game.world.tick).filter(|s| turn && (1..=5).contains(s)).unwrap_or(0);
    let now = (turn, over.is_some(), left);
    if turn && !was.0 {
        plays.write(Sound(sounds::your_turn()));
    }
    if let Some(paid) = over.filter(|paid| *paid != 0 && !was.1) {
        plays.write(Sound(if paid > 0 { sounds::won() } else { sounds::lost() }));
    }
    if left > 0 && left != was.2 {
        plays.write(Sound(crate::audio::shots::hurry(left)));
    }
    *was = now;
}

/// What can be done now, and by which button.
fn board(
    mut commands: Commands,
    (game, session, menu, settings): (Res<Game>, Res<Session>, Res<Menu>, Res<Settings>),
    (controls, key_names, fonts): (Res<Controls>, Res<Labels>, Res<Fonts>),
    mut me: ResMut<Playing>,
    mut shown: Local<Option<(El, Entity)>>,
) {
    let table = table(&game, &session).filter(|_| me.chair < Some(CHAIRS) && me.sits() && !menu.open);
    let you = session.room.as_ref().map_or(u8::MAX, |r| r.you);
    if let Some(t) = table {
        let about = (t.round, t.stage, t.chairs.iter().flatten().flat_map(|c| &c.hands).map(|h| h.cards.len()).sum());
        if me.about != Some(about) {
            me.about = Some(about);
            if let Some(text) = remark(t, you) {
                (me.said, me.age) = (text.into(), 0.0);
            }
        }
    }
    let names = Names::new(&controls, &settings, &key_names);
    let bar = Bar { closes: closes(&session), ..Bar::new(&me, &settings, names, controls.device) };
    let seat = me.chair.and_then(|c| c.checked_sub(CHAIRS)).filter(|_| !menu.open);
    let machine = me.chair.is_some_and(|c| c >= MACHINES) && !menu.open;
    let want = match (table, holdem::table(&game, &session).zip(seat.filter(|s| *s < poker::SEATS))) {
        (Some(t), _) => Some(page(t, you, bar, &session, game.world.tick)),
        (_, Some((t, at))) => Some(poker_page(t, at, bar, &session, game.world.tick)),
        _ if machine => Some(machine_page(bar, game.world.tick)),
        _ if !me.sits() && !menu.open && !me.out.is_empty() && me.out_age < TELLS => Some(bottom().kids([paper(medium(me.out.clone(), 21.0, WORDS))])),
        _ => None,
    };
    if shown.as_ref().map(|s| &s.0) == want.as_ref() {
        return;
    }
    if let Some((_, old)) = shown.take() {
        commands.entity(old).despawn();
    }
    *shown = want.map(|el| {
        let at = el.spawn(&mut commands, &fonts, None, 0.0);
        (el, at)
    });
}

/// Where the lines at the bottom of the screen go, and one of them.
fn bottom() -> El {
    let mut all = column(8.0);
    all.node.position_type = PositionType::Absolute;
    all.node.width = percent(100);
    all.node.bottom = px(26);
    all.node.align_items = AlignItems::Center;
    all
}

fn paper(text: El) -> El {
    let node = Node { padding: UiRect::axes(px(16), px(4)), ..default() };
    El::new(node).fill(PANEL).kids([text])
}

/// What both tables need to say something about buttons and money.
#[derive(Clone, Copy)]
struct Bar<'a> {
    me: &'a Playing,
    names: Names<'a>,
    device: Device,
    points: u32,
    closes: bool,
}

impl<'a> Bar<'a> {
    fn new(me: &'a Playing, settings: &'a Settings, names: Names<'a>, device: Device) -> Self {
        Self { me, names, device, points: settings.style_points, closes: false }
    }

    fn sides(self) -> String {
        match self.device {
            Device::Keyboard => format!("{} {}", self.names.hint(Action::Left), self.names.hint(Action::Right)),
            Device::Gamepad => format!("{} {}", mark(prompts::Look::DPad(Way::Left), "D-pad left"), mark(prompts::Look::DPad(Way::Right), "D-pad right")),
            Device::Wheel => format!("{} {}", mark(prompts::Look::DPad(Way::Left), "Arrow pad left"), mark(prompts::Look::DPad(Way::Right), "Arrow pad right")),
        }
    }

    fn confirm(self) -> String {
        self.names.taps()
    }

    /// Everything at the bottom of the screen for a table: how it stands, what one can do, and by which button.
    fn sheet(self, it: Sheet, tick: u32) -> El {
        let me = self.me;
        let mut all = bottom();
        if me.out_age < TELLS && !me.out.is_empty() {
            all = all.kids([paper(medium(me.out.clone(), 21.0, WORDS))]);
        } else if me.age < 4.5 && !me.said.is_empty() {
            all = all.kids([paper(medium(format!("Dealer: {}", me.said), 21.0, WORDS))]);
        }
        if self.closes {
            all = all.kids([paper(medium(CLOSES, 18.0, WORDS))]);
        }
        let across = |high: f32| Node { width: percent(100), height: px(high), align_items: AlignItems::Center, column_gap: px(18), ..default() };
        // The longest are about a poker hand that somebody with a wide name has won.
        let size = if it.title.chars().count() > 40 { 19.0 } else { 23.0 };
        let fact = |(name, what): (&str, String)| line(7.0).kids([medium(name, 18.0, DIM), bold(what, 24.0, WORDS)]);
        let left = it.clock.and_then(|(until, all)| Some((seconds(until, tick)?, all)));
        let top = El::new(across(30.0)).kids([bold(it.title, size, if it.won || it.mine { ACCENT } else { WORDS }), spring()]).kids(left.map(|(left, all)| clock(left, all, it.mine)));
        let hand = El::new(across(38.0)).kids([bold(it.hand, 31.0, WORDS), spring()]).kids(it.facts.into_iter().map(fact));
        let row = El::new(Node { column_gap: px(8), ..across(66.0) }).kids(it.row);
        let small = |which: u8, action: Action, what: &str| {
            let over = me.over == Some(which);
            let node = Node { padding: UiRect::axes(px(8), px(1)), ..default() };
            let text = format!("{} {what}", self.names.hint(action));
            El::new(node).fill(if over { ACCENT } else { Color::NONE }).spot(Spot::Button(which)).kids([medium(text, 19.0, if over { Color::BLACK } else { WORDS })])
        };
        let rise = it.leaves.then(|| small(RISE, Action::Door, "Stand up"));
        let ranks = it.ranks.is_some().then(|| small(RANKS, Action::Card, "What beats what"));
        // At poker there are the chips instead, as nothing else can be bet.
        let points = it.ranks.is_none().then(|| medium(format!("{} style points", crate::finale::thousands(self.points)), 19.0, DIM));
        let hints = El::new(across(30.0)).kids((!it.hint.is_empty()).then(|| medium(it.hint, 19.0, WORDS))).kids(rise).kids([spring()]).kids(ranks).kids(points);
        let mut sheet = panel(SHEET);
        (sheet.node.row_gap, sheet.node.padding) = (px(5), UiRect::new(px(14), px(20), px(8), px(6)));
        all = all.kids([sheet.kids([top, hand, row, hints])]);
        // Beside it, so that it covers neither the cards nor a button.
        all.kids(it.ranks.filter(|_| me.ranks).map(ranking))
    }

    /// The same for a machine.
    fn show(self, title: String, mut row: Vec<El>, hint: String, leaves: bool) -> El {
        let mut all = bottom();
        // At a machine that takes the place of the title for a moment, or it would lie over the reels.
        let tells = self.me.out_age < TELLS && !self.me.out.is_empty();
        // While he waits to be hit there is only what one has to know for that, or it would cover his two real buttons.
        let says = !tells && self.me.age < 4.5 && !self.me.said.is_empty() && !self.me.may_hit();
        let instead = says && self.me.bonus.is_none() && self.me.chair.is_some_and(|c| c >= MACHINES);
        let mut lines = Vec::new();
        if tells {
            lines.push(paper(medium(self.me.out.clone(), 21.0, WORDS)));
        } else if says {
            let who = self.me.chair.and_then(|c| c.checked_sub(MACHINES)).map_or("Dealer", |i| characters::of(i).name);
            lines.push(paper(medium(format!("{who}: {}", self.me.said), 21.0, WORDS)));
        }
        if !title.is_empty() && !instead {
            lines.push(paper(bold(title, 27.0, WORDS)));
        }
        // His buttons are where the first line would be.
        if self.me.chair == Some(DOLLAH) && !row.is_empty() {
            row.splice(0..0, lines.pop());
        }
        all = all.kids(lines);
        if !row.is_empty() {
            all = all.kids([line(10.0).kids(row)]);
        }
        let over = self.me.over == Some(RISE);
        let rise = leaves.then(|| {
            let text = format!("{} Stand up", self.names.hint(Action::Door));
            let sheet = paper(medium(text, 19.0, if over { Color::BLACK } else { WORDS })).spot(Spot::Button(RISE));
            if over { sheet.fill(ACCENT) } else { sheet }
        });
        if leaves || !hint.is_empty() {
            all = all.kids([line(8.0).kids((!hint.is_empty()).then(|| paper(medium(hint, 19.0, WORDS)))).kids(rise)]);
        }
        if self.me.roll.is_some() {
            return all;
        }
        if self.closes {
            return all.kids([paper(medium(CLOSES, 18.0, WORDS))]);
        }
        all.kids([paper(medium(format!("{} style points", crate::finale::thousands(self.points)), 18.0, DIM))])
    }
}

/// What the sheet of a table says.
struct Sheet {
    title: String,
    /// What they hold.
    hand: String,
    /// The player has won, which is news.
    won: bool,
    facts: Vec<(&'static str, String)>,
    /// When the stage is over, and for how many seconds it lasts at most.
    clock: Option<(u32, u32)>,
    /// They are the one who has to decide.
    mine: bool,
    row: Vec<El>,
    hint: String,
    leaves: bool,
    /// At poker, which of the nine kinds of hands they hold, if any.
    ranks: Option<Option<usize>>,
}

/// How wide the sheet is. It is always as large, so that no button moves under the mouse.
const SHEET: f32 = 800.0;
/// What the server gives for a bet and for a hand.
const BETS: u32 = 10;
const THINK: u32 = 12;

/// What beats what, the best on top, with what they hold themselves marked.
fn ranking(mine: Option<usize>) -> El {
    const SAYS: [&str; 9] = ["Nothing else", "10 10", "J J 5 5", "7 7 7", "Five in a row", "Five of one suit", "K K K 4 4", "9 9 9 9", "In a row, one suit"];
    let mut all = panel(372.0);
    all.node.position_type = PositionType::Absolute;
    (all.node.right, all.node.bottom) = (px(14), px(0));
    (all.node.row_gap, all.node.padding) = (px(1), UiRect::new(px(8), px(12), px(8), px(8)));
    let title = El::new(Node { padding: UiRect::new(px(8), px(8), px(0), px(3)), ..default() }).kids([bold("What beats what", 23.0, WORDS)]);
    all.kids([title]).kids((0..9).rev().map(|kind| {
        let on = mine == Some(kind);
        let (ink, small) = if on { (Color::BLACK, Color::BLACK) } else { (WORDS, DIM) };
        let node = Node { padding: UiRect::axes(px(8), px(2)), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, ..default() };
        El::new(node).fill(if on { ACCENT } else { Color::NONE }).kids([bold(poker::name((kind as u32) << 20), 19.0, ink), medium(SAYS[kind], 18.0, small)])
    }))
}

/// The seconds that are left, one dash for each.
fn clock(left: u32, all: u32, mine: bool) -> El {
    let ink = match left { _ if !mine => DIM, ..=5 => PINK, _ => ACCENT };
    let dash = |i: u32| El::new(Node { width: px(8), height: px(16), ..default() }).fill(if i < left { ink } else { EMPTY });
    let number = El::new(Node { width: px(30), justify_content: JustifyContent::End, ..default() }).kids([bold(format!("{}", left.min(all)), 24.0, if mine { ink } else { DIM })]);
    line(3.0).kids((0..all).map(dash)).kids([number])
}

/// What the buttons are called, beside those that are one of a few choices.
const LESS: u8 = 100;
const MORE: u8 = 101;
const RISE: u8 = 102;
const RANKS: u8 = 103;

/// One thing to choose, with the keys or the mouse.
fn chip(which: u8, text: String, on: bool, can: bool) -> El {
    let node = Node { padding: UiRect::axes(px(20), px(6)), border: UiRect::all(px(2)), min_width: px(118), justify_content: JustifyContent::Center, ..default() };
    let el = El::new(node).fill(if on { ACCENT } else { PANEL }).edge(if on { ACCENT } else { Color::NONE }).kids([bold(text, 25.0, if on { Color::BLACK } else if can { WORDS } else { DIM.with_alpha(0.35) })]);
    if can { el.spot(Spot::Button(which)) } else { el }
}

/// The same at a table, with what it costs or why it can't be had, for a row of so many.
fn choice(which: u8, name: impl Into<String>, note: impl Into<String>, on: bool, can: bool, of: usize) -> El {
    let gap = 8.0;
    let node = Node {
        width: px((SHEET - 40.0 - gap * (of - 1) as f32) / of as f32), height: px(66), flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default()
    };
    let (ink, small) = if on { (Color::BLACK, Color::BLACK) } else if can { (WORDS, DIM) } else { (DIM.with_alpha(0.45), DIM.with_alpha(0.70)) };
    let el = El::new(node).fill(if on { ACCENT } else { EMPTY.with_alpha(if can { 0.85 } else { 0.30 }) });
    let note = note.into();
    let el = el.kids([bold(name, 25.0, ink)]).kids((!note.is_empty()).then(|| medium(note, 17.0, small)));
    if can { el.spot(Spot::Button(which)) } else { el }
}

/// Seconds until the server goes on by itself.
fn seconds(until: u32, tick: u32) -> Option<u32> {
    (until > 0).then(|| until.saturating_sub(tick).div_ceil(TICK_RATE))
}

fn poker_page(t: &poker::Table, at: usize, bar: Bar, session: &Session, tick: u32) -> El {
    let hole = session.room.as_ref().and_then(|r| r.hole);
    let turn = t.turn() == Some(at);
    let all = holdem::options(t, at);
    let pick = if all.get(bar.me.pick).is_some_and(|o| o.can) { bar.me.pick } else { 0 };
    let row = all.into_iter().enumerate().map(|(i, o)| choice(i as u8, o.name, o.note, turn && i == pick, o.can, 5)).collect();
    let bets = matches!(t.stage, poker::Stage::Bets { .. });
    let sheet = Sheet {
        title: holdem::title(t, at, session),
        hand: hole.filter(|_| t.is_in(at)).map(|h| poker::told(&[&h[..], &t.board].concat())).unwrap_or_default(),
        won: t.stage == poker::Stage::Over && t.seats[at].is_some_and(|s| s.paid > 0),
        facts: if bets { vec![("Pot", crate::finale::thousands(t.pot())), ("Your chips", crate::finale::thousands(t.seats[at].map_or(0, |s| s.stack)))] } else { Vec::new() },
        clock: Some((t.until, holdem::THINK)).filter(|_| bets && t.turn().and_then(|i| t.seats[i]).is_some_and(|s| !s.bot)),
        mine: turn,
        row,
        hint: if turn { format!("{} Choose     {} Do it", bar.sides(), bar.confirm()) } else { String::new() },
        leaves: true,
        ranks: Some(hole.filter(|_| t.is_in(at)).map(|h| (poker::worth(&[&h[..], &t.board].concat()) >> 20) as usize)),
    };
    bar.sheet(sheet, tick)
}

/// Why nothing can be bet.
const BROKE: &str = "No points left. The road pays better anyway";

fn machine_page(bar: Bar, tick: u32) -> El {
    let me = bar.me;
    // The house goes on by itself then.
    let left = |until: u32| seconds(until, tick).map_or(String::new(), |s| format!("   {s}"));
    if let Some(sand) = me.sand.filter(|_| me.spun > reels::SEEN) {
        let title = reels::told(&sand, me.sand_age);
        if sand.picked.is_some() {
            return bar.show(title, Vec::new(), String::new(), false);
        }
        let title = title + &left(sand.until);
        let row = ["Left", "Middle", "Right"].into_iter().enumerate().map(|(i, name)| chip(i as u8, name.into(), i == me.picks(), true)).collect();
        return bar.show(title, row, format!("{} Choose     {} Dig", bar.sides(), bar.confirm()), true);
    }
    if let Some(roll) = me.roll.filter(|_| me.spun > reels::SEEN) {
        if !me.may_hit() {
            return bar.show(reels::told_there(&roll, me.roll_age), Vec::new(), String::new(), false);
        }
        let asks = if roll.hits + 1 < slots::HITS { "How hard?" } else { "Last shot" };
        // Each in the color of the rings where he can end with it.
        let clubs = [("Putt", slots::PUTT, AQUA), ("Drive", slots::DRIVE, super::kit::ROSE)].into_iter().enumerate().map(|(i, (name, far, rim))| {
            let mut el = chip(i as u8, format!("{name}  {}", reels::ends(&roll, far)), i == me.pick, true).edge(Color::srgb_u8((rim >> 16) as u8, (rim >> 8) as u8, rim as u8));
            el.node.border = UiRect::all(px(3));
            el
        });
        return bar.show(format!("{asks}{}", left(roll.until)), clubs.collect(), format!("{} Choose     {} Hit him", bar.sides(), bar.confirm()), true);
    }
    if me.due.is_none() && bar.points < slots::STAKE {
        return bar.show(BROKE.into(), Vec::new(), String::new(), true);
    }
    let counts = me.won.is_some_and(|points| points > 0 && glass::counts(me.counted, points / slots::STAKE));
    // Nor does what one has give it away.
    let bar = Bar { points: bar.points.saturating_sub(me.won.filter(|_| counts).unwrap_or(0)), ..bar };
    let title = match me.won {
        _ if me.due.is_some() => "Three reels, no brakes".into(),
        Some(0) if me.chair == Some(DOLLAH) => format!("He slept through that. {} points a spin", slots::STAKE),
        Some(0) => format!("Straight into the sand. {} points a spin", slots::STAKE),
        // That the stake is back is said above.
        Some(slots::STAKE) | None => format!("{} points a spin", slots::STAKE),
        // One number is enough, and the machine shows it.
        Some(_) if counts => "It is still counting".into(),
        Some(points) => format!("You win {} points", crate::finale::thousands(points)),
    };
    let ready = me.due.is_none() && me.spun > PULL;
    bar.show(title, vec![chip(0, "Spin".into(), ready, ready)], format!("{} Spin", bar.confirm()), true)
}

fn page(t: &Table, you: u8, bar: Bar, session: &Session, tick: u32) -> El {
    let mine = t.chair_of(you).and_then(|c| t.chairs[c].as_ref());
    let (me, most) = (bar.me, bar.points);
    let (sides, confirm) = (bar.sides(), bar.confirm());
    let watches = mine.is_some_and(|c| c.hands.is_empty());
    let turn = t.asks(you).is_some();
    let bets = t.stage == Stage::Bets && mine.is_some_and(|c| c.bet == 0);
    let broke = bets && most < LEAST.into();
    let name = |id: u8| session.room.iter().flat_map(|r| &r.players).find(|p| p.id == id).map(|p| p.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Somebody".into());
    let paid = mine.map_or(0, |c| c.paid);
    let title = match t.stage {
        _ if broke => BROKE.into(),
        Stage::Bets if bets => "Your bet".into(),
        Stage::Bets => "Your bet is down".into(),
        // Whoever has split has to know which of the two.
        Stage::Turn { hand, .. } if turn && mine.is_some_and(|c| c.hands.len() > 1) => if hand == 0 { "Your first hand" } else { "Your second hand" }.into(),
        Stage::Turn { .. } if turn => "Your turn".into(),
        _ if watches && bar.closes => String::new(),
        _ if watches => "You're in on the next deal".into(),
        Stage::Turn { chair, .. } => t.chairs[usize::from(chair)].as_ref().map_or(String::new(), |c| format!("{}'s turn", name(c.player))),
        Stage::Deal => "Cards are coming".into(),
        Stage::Dealer => "The dealer's turn".into(),
        Stage::Paid if paid == 0 => "Push. You keep your bet".into(),
        Stage::Paid => format!("You {} {} points", if paid > 0 { "win" } else { "lose" }, crate::finale::thousands(paid.unsigned_abs().into())),
    };
    let row = if bets && !broke {
        let bet = u32::from(me.bet.max(LEAST));
        let (less, more) = (bet > LEAST.into(), bet < most.min(MOST.into()) / u32::from(STEP) * u32::from(STEP));
        let ends = |can: bool, end: u16| if can { format!("{STEP}") } else { format!("{} {end}", if end == LEAST { "Least is" } else { "Most is" }) };
        vec![
            choice(LESS, "-", ends(less, LEAST), me.over == Some(LESS) && less, less, 3),
            choice(0, format!("Bet {bet}"), "Then the cards come", true, true, 3),
            choice(MORE, "+", if !more && bet < MOST.into() { "All you have".into() } else { ends(more, MOST) }, me.over == Some(MORE) && more, more, 3),
        ]
    } else {
        let all = options(t, you, most);
        let pick = if all[me.pick.min(3)].can { me.pick } else { 0 };
        all.into_iter().enumerate().map(|(i, o)| choice(i as u8, o.name, o.note, turn && i == pick, o.can, 4)).collect()
    };
    // Not before the cards are there.
    let dealt = !matches!(t.stage, Stage::Bets | Stage::Deal);
    let hand = match (t.asks(you), mine) {
        _ if !dealt => String::new(),
        (Some(hand), Some(c)) => holds(&hand.cards, c.hands.len() > 1),
        (_, Some(c)) => c.hands.iter().map(|h| holds(&h.cards, c.hands.len() > 1)).collect::<Vec<_>>().join(" and "),
        _ => String::new(),
    };
    let stake = mine.map_or(0, |c| if c.hands.is_empty() { c.bet } else { c.stake() });
    let dealer = (dealt && !t.dealer.is_empty()).then(|| ("Dealer", holds(&t.dealer, t.hidden)));
    let sheet = Sheet {
        title,
        hand: match () { _ if bets && !broke => format!("From {LEAST} to {MOST} points"), _ if hand.is_empty() => hand, _ => format!("You have {hand}") },
        won: t.stage == Stage::Paid && paid > 0,
        facts: dealer.into_iter().chain((stake > 0 && t.stage != Stage::Paid).then(|| ("Your bet", stake.to_string()))).collect(),
        clock: match t.stage { Stage::Bets if !broke => Some((t.until, BETS)), Stage::Turn { .. } => Some((t.until, THINK)), _ => None },
        mine: turn || bets,
        row,
        hint: match () { _ if bets && !broke => format!("{sides} Change it     {confirm} Bet"), _ if turn => format!("{sides} Choose     {confirm} Do it"), _ => String::new() },
        // In the middle of a hand one stays, or it counts as standing on what is there.
        leaves: watches || t.stage == Stage::Bets,
        ranks: None,
    };
    bar.sheet(sheet, tick)
}

/// For pictures: the player on the second stool, and so many others. See `postcards`.
pub fn sample(which: u32, others: u8) -> Table {
    use protocol::cards::{Chair, Hand};
    let hand = |cards: &[u8], stake: u16| Hand { cards: cards.iter().map(|c| Card(*c)).collect(), stake, done: false };
    let mut t = Table { round: which, ..Table::default() };
    let all = [(0u8, hand(&[14, 7], 200), 200), (1, hand(&[12, 45, 28], 100), 100), (2, hand(&[33, 40], 250), -250), (3, hand(&[26, 25], 50), 75)];
    for (chair, hand, paid) in all {
        let player = [1, 0, 2, 3][usize::from(chair)];
        if player <= others {
            let bets = which == 3;
            let bet = if bets && player == 0 { 0 } else { hand.stake };
            t.chairs[usize::from(chair)] = Some(Chair { player, bet, hands: if bets { Vec::new() } else { vec![hand] }, paid: if which == 2 { paid } else { 0 } });
        }
    }
    match which {
        1 => (t.stage, t.dealer, t.hidden) = (Stage::Turn { chair: 1, hand: 0 }, vec![Card(23)], true),
        17 => {
            (t.stage, t.dealer, t.hidden) = (Stage::Turn { chair: 1, hand: 1 }, vec![Card(23)], true);
            if let Some(mine) = &mut t.chairs[1] {
                mine.hands = vec![hand(&[7, 45, 28], 100), hand(&[33, 0], 100)];
            }
        }
        2 => (t.stage, t.dealer) = (Stage::Paid, vec![Card(23), Card(4), Card(20)]),
        _ => {}
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_house_helps_whoever_has_nothing_left_once() {
        let mut s = Settings { style_points: 5_000, ..Settings::default() };
        let t = 1_000_000_000;
        settle(&mut s, -4_980);
        assert!(gift(&mut s, t) && !gift(&mut s, t + 60));
        assert_eq!(s.style_points, 320);
        settle(&mut s, -320);
        assert_eq!((gift(&mut s, t + AGAIN - 1), gift(&mut s, t + AGAIN)), (false, true));
        // Files from when there was a limit remember the gift, too.
        assert_eq!(Evening::from_text(&s.evening.to_text()), s.evening);
        assert_eq!(Evening::from_text("1798000000 1797000000 850"), Evening { gift: 1_797_000_000 });
    }

    #[test]
    fn nobody_loses_more_than_they_have_put_down() {
        let new = || (Settings { style_points: 5_000, ..Settings::default() }, Playing::default());
        // Whoever has never played pays for nothing.
        let (mut s, mut me) = new();
        me.pay(&mut s, -4_000_000);
        for pull in [7, 8, 9] {
            me.at_machine(Some(&slots::Play { pull, stops: [1, 2, 3], ..default() }), &mut s, 0.1);
        }
        assert_eq!(s.style_points, 5_000);
        // At poker it is what they brought and what they have won with it.
        let (mut s, mut me) = new();
        me.puts_down(&Request::Poker(poker::Wish::Sit(0, 1_000)), None, 0);
        [500, -900, -4_000_000].into_iter().for_each(|paid| me.pay(&mut s, paid));
        assert_eq!(s.style_points, 4_000);
        // A bet that was doubled, and a smaller one that came too late. The meet was closed before they saw how it ended.
        let (mut s, mut me) = new();
        let table = sample(1, 0);
        for wish in [Wish::Bet(100), Wish::Bet(50), Wish::Play(Choice::Double, table.moment(0).unwrap())] {
            me.puts_down(&Request::Table(wish), Some(&table), 0);
        }
        for hand in me.news_after(&[Settled { round: 3, paid: -200 }]) {
            me.pay(&mut s, hand.paid);
        }
        assert_eq!((s.style_points, me.risk), (4_800, 0));
    }

    #[test]
    fn a_hand_is_paid_once_whether_anybody_saw_it_end_or_not() {
        let hand = |round: u32, paid: i32| Settled { round, paid };
        let mut me = Playing::default();
        let news = |me: &mut Playing, last: &[(u8, Settled)]| me.news(1, last, 1).iter().map(|h| h.paid).collect::<Vec<_>>();
        // Nobody else's, and each of their own only the first time it is there.
        let mut last = vec![(2, hand(7, 500)), (1, hand(7, -100))];
        assert_eq!((news(&mut me, &last), news(&mut me, &last)), (vec![-100], vec![]));
        // Two more ended while the line was gone, and the oldest one is forgotten by then.
        last = vec![(1, hand(8, 300)), (1, hand(9, -50))];
        assert_eq!((news(&mut me, &last), news(&mut me, &last)), (vec![300, -50], vec![]));
        last.push((1, hand(10, 25)));
        assert_eq!((news(&mut me, &last), news(&mut me, &last)), (vec![25], vec![]));
        // Then the meet is closed with one more, and the next one forgets the rounds of this one.
        let settled = [hand(9, -50), hand(10, 25), hand(11, 75)];
        assert_eq!(me.news_after(&settled), [hand(11, 75)]);
        assert_eq!(news(&mut me, &[(1, hand(90, 5))]), [5]);
        assert!(me.news_after(&settled).is_empty());
    }
    #[test]
    fn a_machine_takes_and_pays_everything_once() {
        use protocol::slots::{Bunker, Play, Roll};
        let mut s = Settings { style_points: 1_000, ..Settings::default() };
        // For more pulls than there are here.
        let mut me = Playing { risk: 1_000, ..Playing::default() };
        let quiet = Play { player: 0, machine: casino::DOLLAH as u8, pull: 7, stops: [0, 1, 2], ..Play::default() };
        let mut sees = |play: Option<Play>, dt: f32| {
            me.at_machine(play.as_ref(), &mut s, dt);
            me.at_machine(play.as_ref(), &mut s, 0.0);
            s.style_points
        };
        let at = |pull: u32, hits: u8, at: u8| Some(Play { pull, stops: [2, 1, 1], roll: Some(Roll { hits, at, from: at, hard: false, until: 0 }), ..quiet });
        let ended = |play: Option<Play>| play.map(|p| Play { bunker: None, roll: None, last: p.bonus().map(|b| (p.pull, b)), ..p });
        // To sit down costs nothing. Then three keys, and he goes from 450 over 550 to 700.
        assert_eq!((sees(Some(quiet), 0.1), sees(at(8, 0, 2), 0.1), sees(at(8, 0, 2), 3.0), sees(at(8, 1, 3), 1.0)), (1_000, 975, 975, 975));
        assert_eq!((sees(at(8, 2, 4), 1.0), sees(ended(at(8, 2, 4)), 4.0), sees(None, 1.0)), (975, 1_675, 1_675));
        // The line is lost on 800 and nothing changes until it is back. He goes on to 1,000, and that is paid once.
        assert_eq!((sees(Some(quiet), 0.1), sees(at(9, 0, 5), 3.0), sees(at(9, 0, 5), 9.0), sees(at(9, 1, 7), 5.0)), (1_675, 1_650, 1_650, 1_650));
        assert_eq!((sees(ended(at(9, 1, 7)), 5.0), sees(ended(at(9, 1, 7)), 5.0)), (2_650, 2_650));
        // The next pull is heard of only after a break, and then the driveway has closed when the line is back once more.
        assert_eq!((sees(at(10, 0, 2), 9.0), sees(at(10, 0, 2), 9.0), sees(ended(at(10, 0, 2)), 0.1), sees(None, 1.0)), (2_625, 2_625, 3_075, 3_075));
        // The session ends on 450, which is paid at once and not again.
        assert_eq!((sees(Some(quiet), 0.1), sees(at(11, 0, 2), 3.0), sees(None, 0.1), sees(at(11, 0, 2), 5.0), sees(None, 0.1)), (3_075, 3_050, 3_500, 3_500, 3_500));
        // The same in the bunker, for whoever gets up. A pull that was never taken from the points doesn't pay either.
        let sand = |pull: u32, won: u32| Some(Play { machine: 3, pull, stops: [2, 6, 9], bunker: Some(Bunker { dig: 0, won, picked: None, until: 0 }), ..quiet });
        assert_eq!((sees(Some(quiet), 0.1), sees(sand(20, 2), 3.0), sees(sand(20, 8), 3.0), sees(None, 0.1)), (3_500, 3_475, 3_475, 3_675));
        assert_eq!((sees(sand(21, 2), 3.0), sees(ended(sand(21, 2)), 3.0), sees(None, 0.1)), (3_675, 3_675, 3_675));
        // Two lemons give back the stake, also for whoever gets up before the reels stand.
        let lemons = Some(Play { pull: 31, stops: [1, 2, 0], ..quiet });
        assert_eq!((sees(Some(quiet), 0.1), sees(lemons, 0.1), sees(None, 0.1), sees(lemons, 9.0), sees(None, 0.1)), (3_675, 3_650, 3_675, 3_675, 3_675));
    }
}
