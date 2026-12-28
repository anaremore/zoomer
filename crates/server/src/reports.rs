//! What players report about each other, for whoever runs the server, and whom they banned or muted for it. It is
//! one small file next to the leaderboards, with how many played on each day and what the owner did. Only whoever knows
//! the password for it sees the pages, which are in `pages.rs`.

use std::{
    collections::HashMap,
    fs,
    net::IpAddr,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use identity::friends::Code;
use protocol::{MAX_SAY, MONTHS, Password, Refusal, Who, Why, clean_code, clean_name, clean_say};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

use crate::discord::Notes;

/// So many are kept, and for so long. It says so in docs/PRIVACY.md.
const KEPT: usize = 1000;
const KEPT_FOR: u64 = 90 * DAY;
pub const DAY: u64 = 24 * 60 * 60;
pub const DAYS: usize = 28;
/// So much of what the owner did.
const DONE: usize = 200;
/// Bans and mutes that are over. Far more than anybody hands out in 90 days.
const PAST: usize = 1000;
/// From one address in a day, or somebody could push out what others say about them.
const A_DAY: usize = 10;
/// Lines of chat that go with one.
pub const LINES: usize = 10;
/// Nobody is muted for longer, in days.
const MUTED: u64 = 30;
/// Between two messages to everybody.
const MESSAGE_EVERY: Duration = Duration::from_secs(30);
/// What is counted as played, by `Day::played`. Only ever add at the end: the file has the numbers.
pub const MODES: [&str; 8] = ["Golf", "Race", "Cut Up", "Getaway", "Party Night", "Downhill", "Car Meet", "Mini Golf"];

/// Everything that is in the file. Whatever is new since 0.5.1 can be missing.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Book {
    pub reports: Vec<Report>,
    pub bans: Vec<Ban>,
    /// The number of the next report.
    next: u64,
    #[serde(default)]
    pub days: Vec<Day>,
    /// Those who can play, but neither write nor talk.
    #[serde(default)]
    pub mutes: Vec<Ban>,
    /// Bans and mutes that are over.
    #[serde(default)]
    pub past: Vec<Past>,
    /// What the owner did, the newest last.
    #[serde(default)]
    pub done: Vec<Done>,
}

/// How much was going on. Only ever numbers, and nobody's name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Day {
    /// Since 1970, where the owner lives.
    pub day: u64,
    /// People in lobbies at once.
    pub most: usize,
    /// How often somebody came into a lobby.
    pub came: u32,
    /// How often somebody couldn't, as the server was full.
    pub full: u32,
    /// Matches that began, by `MODES`.
    #[serde(default)]
    pub played: Vec<u32>,
}

/// Somebody who can't come into any lobby here, or can't write and talk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ban {
    /// What they were called then.
    pub name: String,
    pub code: String,
    pub why: String,
    /// Seconds since 1970. None is for good.
    pub until: Option<u64>,
    /// Since when. 0 in what an older server wrote.
    #[serde(default)]
    pub at: u64,
}

/// A ban or a mute that is over.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Past {
    pub name: String,
    pub code: String,
    pub why: String,
    pub mute: bool,
    pub from: u64,
    /// When it ended, by itself or by the owner.
    pub ended: u64,
}

/// Something the owner did.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Done {
    pub at: u64,
    /// In words, with the name of whoever it was about.
    pub what: String,
}

/// What a muted player is told, and until when it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Muted {
    pub until: u64,
    pub says: String,
}

/// What a button on the pages does.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// Dealt with: all that is open about this player.
    Dismiss(Who),
    /// The same for one report about somebody without a friend code.
    DismissOne(u64),
    /// For so many days, 0 is for good. `why` is one of `Why::ALL`, or what they were reported for last.
    Ban { who: Who, days: u64, why: Option<u8> },
    Mute { who: Who, days: u64, why: Option<u8> },
    Unban(Who),
    Unmute(Who),
    /// A lobby, by its code.
    Close(String),
    /// A message to everybody: asked once more, sent, or changed after all.
    Ask(String),
    Send(String),
    Change(String),
    /// A record off the leaderboards, and what its player is called there.
    Strike { number: u64, name: String },
}

/// What has to happen in the lobbies after an order.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Nothing,
    Out(Who, Refusal),
    Muted(Who, Muted),
    Unmuted(Who),
}

/// One player told by another.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    /// Given by `Reports::add`.
    pub number: u64,
    /// Seconds since 1970.
    pub at: u64,
    pub lobby: String,
    pub why: String,
    pub about: Person,
    pub by: Person,
    /// The last things said there, the newest last.
    pub chat: Vec<Said>,
    /// What was played there: `sim::Road::index` and the place in `MODES`. For the way to the records.
    #[serde(default)]
    pub road: Option<u8>,
    #[serde(default)]
    pub kind: Option<u8>,
    /// The owner has seen to it. It stays for its 90 days, for whoever looks the player up.
    #[serde(default)]
    pub dealt: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Said {
    pub name: String,
    pub text: String,
    /// By whoever the report is about. The name doesn't tell, as two can look the same.
    pub theirs: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub name: String,
    /// Their friend code, if they have shown who they are.
    pub code: Option<String>,
}

impl Person {
    pub fn new(name: &str, who: Option<Who>) -> Self {
        Self { name: name.into(), code: who.map(|w| Code(w).to_string()) }
    }
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs())
}

pub struct Reports {
    pub password: Password,
    pub since: u64,
    /// Goes along with every button, so that no other page can press one in the owner's browser.
    pub key: String,
    /// Seconds that the owner's clock is ahead of UTC. Days begin at their midnight.
    pub offset: i64,
    all: Arc<Mutex<Book>>,
    /// When those from an address came, of the last day. In memory only.
    lately: Mutex<HashMap<IpAddr, Vec<u64>>>,
    /// The disk may be slow, and whoever reports holds up all lobbies.
    clerk: Sender<()>,
    file: Arc<File>,
    /// Hears of new reports, if the owner wants to.
    notes: Option<Arc<Notes>>,
    /// When the last message to everybody went out.
    sent: Mutex<Option<Instant>>,
}

/// Where it is written, by one at a time.
struct File {
    path: PathBuf,
    writing: Mutex<()>,
    /// There is something that isn't on the disk yet and can wait a little.
    waits: AtomicBool,
}

fn lock(all: &Mutex<Book>) -> MutexGuard<'_, Book> {
    all.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn drop_old(all: &mut Book, now: u64) {
    all.reports.retain(|r| r.at.saturating_add(KEPT_FOR) > now);
    let over = all.reports.len().saturating_sub(KEPT);
    all.reports.drain(..over);
    for (mute, list) in [(false, &mut all.bans), (true, &mut all.mutes)] {
        let over = |b: &Ban| b.until.is_some_and(|until| until <= now);
        all.past.extend(list.iter().filter(|b| over(b)).map(|b| b.over(mute, b.until.unwrap_or(now))));
        list.retain(|b| !over(b));
    }
    all.past.retain(|p| p.ended.saturating_add(KEPT_FOR) > now);
    all.done.retain(|d| d.at.saturating_add(KEPT_FOR) > now);
    let over = all.past.len().saturating_sub(PAST);
    all.past.drain(..over);
    let over = all.done.len().saturating_sub(DONE);
    all.done.drain(..over);
}

impl Ban {
    fn over(&self, mute: bool, ended: u64) -> Past {
        Past { name: self.name.clone(), code: self.code.clone(), why: self.why.clone(), mute, from: self.at, ended }
    }

    fn holds(&self, code: &str, now: u64) -> bool {
        self.code == code && self.until.is_none_or(|until| until > now)
    }
}

/// The day it is where clocks are `offset` seconds ahead of UTC, since 1970.
pub fn today(offset: i64) -> u64 {
    ((now() as i64).saturating_add(offset).max(0) as u64) / DAY
}

/// "1 week", as on the buttons. 0 is for good.
pub fn span(days: u64) -> String {
    match days {
        0 => "good".into(),
        1 => "1 day".into(),
        7 => "1 week".into(),
        n => format!("{n} days"),
    }
}

/// Year, month from 1, day, hour and minute of a moment, where clocks are `offset` seconds ahead of UTC.
pub fn calendar(at: u64, offset: i64) -> (i64, usize, u8, u8, u8) {
    let at = (at as i64).saturating_add(offset).max(0) as u64;
    let (days, rest) = ((at / DAY) as i64, at % DAY);
    // Howard Hinnant's way to count in years that begin in March.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day = z.rem_euclid(146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let (d, m) = (day - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    (year + era * 400 + i64::from(m <= 2), m as usize, d as u8, (rest / 3600) as u8, (rest / 60 % 60) as u8)
}

/// "Jan 4"
pub fn date(at: u64, offset: i64) -> String {
    let (_, month, day, ..) = calendar(at, offset);
    format!("{} {day}", MONTHS[month - 1])
}

impl Reports {
    /// Whether there may be some from before.
    pub fn any(boards: &Path) -> bool {
        boards.with_file_name("reports.json").exists()
    }

    /// In the same folder as the leaderboards. `offset`: how many seconds the owner's clock is ahead of UTC.
    pub fn open(boards: &Path, password: Password, offset: i64, notes: Option<Arc<Notes>>) -> std::io::Result<Self> {
        let path = boards.with_file_name("reports.json");
        let mut all: Book = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|error| {
                // It might be the only copy.
                let aside = path.with_extension("damaged");
                eprintln!("reports: {error}. The file is now {}", aside.display());
                let _ = fs::rename(&path, &aside);
                Book::default()
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Book::default(),
            Err(error) => return Err(error),
        };
        drop_old(&mut all, now());
        let all = Arc::new(Mutex::new(all));
        let (clerk, orders) = channel();
        let file = Arc::new(File { path, writing: Mutex::default(), waits: AtomicBool::new(false) });
        let (theirs, paper) = (all.clone(), file.clone());
        std::thread::Builder::new().name("reports".into()).spawn(move || keep(&paper, &theirs, &orders))?;
        // What got too old while the server was off goes from the disk too.
        let _ = clerk.send(());
        let key = hex(&crate::rooms::random::<16>());
        Ok(Self { password, since: now(), key, offset, all, lately: Mutex::default(), clerk, file, notes, sent: Mutex::default() })
    }

    /// Everything, as it is now. A copy: whoever wants to know if somebody is banned holds up all lobbies meanwhile.
    pub fn book(&self) -> Book {
        let mut all = lock(&self.all);
        drop_old(&mut all, now());
        all.clone()
    }

    /// Onto the disk right now, as the server stops.
    pub fn save(&self) {
        self.file.write(&self.all);
    }

    /// The day it is for the owner, since 1970.
    pub fn today(&self) -> u64 {
        today(self.offset)
    }

    /// False if there were too many from there today.
    pub fn add(&self, from: IpAddr, mut report: Report) -> bool {
        let mut lately = self.lately.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let day_ago = now().saturating_sub(DAY);
        lately.retain(|_, all| {
            all.retain(|at| *at > day_ago);
            !all.is_empty()
        });
        let theirs = lately.entry(from).or_default();
        if theirs.len() >= A_DAY {
            return false;
        }
        theirs.push(now());
        drop(lately);
        let mut all = lock(&self.all);
        report.number = all.next;
        all.next += 1;
        all.reports.push(report);
        drop(all);
        let _ = self.clerk.send(());
        if let Some(notes) = &self.notes {
            notes.reported();
        }
        true
    }

    fn day<T>(&self, change: impl FnOnce(&mut Day) -> T) -> T {
        let today = self.today();
        let days = &mut lock(&self.all).days;
        if days.last().is_none_or(|d| d.day != today) {
            days.push(Day { day: today, ..Day::default() });
        }
        days.retain(|d| d.day + DAYS as u64 > today && d.day <= today);
        let done = change(days.last_mut().expect("just made"));
        self.file.waits.store(true, Relaxed);
        done
    }

    /// Somebody came into a lobby, or found the server full. `players`: how many are here now.
    pub fn counts(&self, players: usize, full: bool) {
        self.day(|day| {
            day.most = day.most.max(players);
            *if full { &mut day.full } else { &mut day.came } += 1;
        });
    }

    /// A match began, of this one of `MODES`.
    pub fn played(&self, kind: usize) {
        self.day(|day| {
            day.played.resize(MODES.len().max(day.played.len()), 0);
            if let Some(count) = day.played.get_mut(kind) {
                *count += 1;
            }
        });
    }

    /// What a banned player reads, if they are.
    pub fn banned(&self, who: &Who) -> Option<Refusal> {
        let (code, now) = (Code(*who).to_string(), now());
        let all = lock(&self.all);
        let ban = all.bans.iter().find(|b| b.holds(&code, now))?;
        let why = Why::ALL.iter().position(|w| w.name() == ban.why).map_or(u8::MAX, |w| w as u8);
        let (month, day) = ban.until.map_or((0, 0), |until| {
            let (_, month, day, ..) = calendar(until, self.offset);
            (month as u8, day)
        });
        Some(Refusal::BannedFor { why, month, day })
    }

    pub fn muted(&self, who: &Who) -> Option<Muted> {
        let (code, now) = (Code(*who).to_string(), now());
        let all = lock(&self.all);
        let mute = all.mutes.iter().find(|b| b.holds(&code, now))?;
        Some(self.says(mute))
    }

    fn says(&self, mute: &Ban) -> Muted {
        let until = mute.until.unwrap_or(u64::MAX);
        let why = if mute.why.is_empty() { String::new() } else { format!(" for {}", mute.why.to_lowercase()) };
        Muted { until, says: format!("Muted{why} until {}. Chat and voice are off for you.", date(until, self.offset)) }
    }

    /// Whether a message to everybody may go out now. If not, how many seconds are left.
    pub fn may_send(&self) -> Result<(), u64> {
        let mut sent = self.sent.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        match sent.map(|at| MESSAGE_EVERY.saturating_sub(at.elapsed())) {
            Some(left) if !left.is_zero() => Err(left.as_secs() + u64::from(left.subsec_nanos() > 0)),
            _ => {
                *sent = Some(Instant::now());
                Ok(())
            }
        }
    }

    /// What somebody pressed on a page, and where to go after it. None if it doesn't come from there.
    pub fn read(&self, form: &str) -> Option<(Order, Option<String>)> {
        let fields = fields(form)?;
        let field = |name: &str| fields.iter().find(|f| f.0 == name).map(|f| f.1.as_str());
        if !bool::from(field("key")?.as_bytes().ct_eq(self.key.as_bytes())) {
            return None;
        }
        let number = |name: &str| field(name)?.parse::<u64>().ok();
        let who = || Some(Code::read(field("code")?)?.0);
        let days = || number("days").filter(|d| [0, 1, 7, 30].contains(d));
        let why = || field("why").and_then(|w| w.parse::<u8>().ok()).filter(|w| usize::from(*w) < Why::ALL.len());
        // Plain text, as chat is: one line, nothing hidden in it, and no longer than a line of chat.
        let text = || clean_say(field("text")?).filter(|t| t.chars().count() <= MAX_SAY);
        let order = match field("do")? {
            "dismiss" => who().map(Order::Dismiss).or_else(|| number("report").map(Order::DismissOne))?,
            "ban" => Order::Ban { who: who()?, days: days()?, why: why() },
            "mute" => Order::Mute { who: who()?, days: days()?, why: why() },
            "unban" => Order::Unban(who()?),
            "unmute" => Order::Unmute(who()?),
            "close" => Order::Close(clean_code(field("lobby")?)?),
            "ask" => Order::Ask(text()?),
            "send" => Order::Send(text()?),
            "change" => Order::Change(text().unwrap_or_default()),
            "strike" => Order::Strike { number: number("record")?, name: clean_name(field("name").unwrap_or_default()) },
            _ => return None,
        };
        // Only ever to one of our own pages.
        let back = field("back").filter(|b| {
            let (page, rest) = b.split_once('?').unwrap_or((b, ""));
            ["records", "players"].contains(&page) && rest.len() < 200 && rest.bytes().all(|c| c.is_ascii_alphanumeric() || b"=&-".contains(&c))
        });
        Some((order, back.map(Into::into)))
    }

    /// Writes down that the owner did something.
    pub fn wrote(&self, what: String) {
        lock(&self.all).done.push(Done { at: now(), what });
        let _ = self.clerk.send(());
    }

    /// Does what is about this file, and says what has to happen in the lobbies.
    #[cfg(test)]
    pub fn follow(&self, order: &Order) -> Effect {
        self.follow_as(order, None)
    }

    /// `here`: what the player it is about is called right now, if they are in a lobby. Otherwise a ban or mute has
    /// the name of the last report about them.
    pub fn follow_as(&self, order: &Order, here: Option<String>) -> Effect {
        let mut all = lock(&self.all);
        let now = now();
        let mut effect = Effect::Nothing;
        let done = match *order {
            Order::Dismiss(who) => {
                let code = Code(who).to_string();
                let mut open: Vec<_> = all.reports.iter_mut().filter(|r| !r.dealt && r.about.code.as_deref() == Some(&code)).collect();
                open.iter_mut().for_each(|r| r.dealt = true);
                open.last().map(|r| match open.len() {
                    1 => format!("Dismissed a report about {}", r.about.name),
                    count => format!("Dismissed {count} reports about {}", r.about.name),
                })
            }
            Order::DismissOne(number) => {
                let report = all.reports.iter_mut().find(|r| r.number == number && !r.dealt && r.about.code.is_none());
                report.map(|r| {
                    r.dealt = true;
                    format!("Dismissed a report about {}", r.about.name)
                })
            }
            Order::Ban { who, days, why } | Order::Mute { who, days, why } => {
                let mute = matches!(order, Order::Mute { .. });
                let days = if mute && (days == 0 || days > MUTED) { MUTED } else { days };
                let code = Code(who).to_string();
                let last = all.reports.iter().rev().find(|r| r.about.code.as_deref() == Some(&code)).map(|r| (r.about.name.clone(), r.why.clone()));
                let known = || all.bans.iter().chain(&all.mutes).rev().map(|b| &b.name).chain(all.past.iter().rev().map(|p| &p.name)).next().cloned();
                let name = last.as_ref().map(|l| l.0.clone()).or(here).or_else(known).unwrap_or("Player".into());
                let why = why.map(|w| Why::ALL[usize::from(w)].name().into()).or(last.map(|l| l.1)).unwrap_or_default();
                let ban = Ban { name: name.clone(), code: code.clone(), why, until: (days > 0).then(|| now + days * DAY), at: now };
                all.reports.iter_mut().filter(|r| r.about.code.as_deref() == Some(&code)).for_each(|r| r.dealt = true);
                let list = if mute { &mut all.mutes } else { &mut all.bans };
                // A second press of the same button changes nothing, and tells nobody anything twice.
                let same = |b: &Ban| b.code == code && b.until.is_some() == ban.until.is_some() && b.until.unwrap_or(0).abs_diff(ban.until.unwrap_or(0)) < 3600;
                if list.iter().any(same) {
                    drop(all);
                    let _ = self.clerk.send(());
                    return Effect::Nothing;
                }
                list.retain(|b| b.code != code);
                list.push(ban.clone());
                drop(all);
                effect = match mute {
                    true => Effect::Muted(who, self.says(&ban)),
                    false => Effect::Out(who, self.banned(&who).unwrap_or(Refusal::Banned)),
                };
                all = lock(&self.all);
                Some(format!("{} {name} for {}", if mute { "Muted" } else { "Banned" }, span(days)))
            }
            Order::Unban(who) | Order::Unmute(who) => {
                let mute = matches!(order, Order::Unmute(_));
                let code = Code(who).to_string();
                let list = if mute { &mut all.mutes } else { &mut all.bans };
                let found = list.iter().position(|b| b.code == code).map(|at| list.remove(at));
                found.map(|ban| {
                    all.past.push(ban.over(mute, now));
                    if mute {
                        effect = Effect::Unmuted(who);
                    }
                    format!("Ended the {} of {}", if mute { "mute" } else { "ban" }, ban.name)
                })
            }
            Order::Close(_) | Order::Ask(_) | Order::Send(_) | Order::Change(_) | Order::Strike { .. } => None,
        };
        all.done.extend(done.map(|what| Done { at: now, what }));
        drop(all);
        let _ = self.clerk.send(());
        effect
    }
}

/// What a form says, with `%20` and `+` read as a browser writes them. None if it isn't text.
fn fields(form: &str) -> Option<Vec<(String, String)>> {
    let plain = |part: &str| {
        let (mut bytes, mut rest) = (Vec::with_capacity(part.len()), part.bytes());
        while let Some(b) = rest.next() {
            bytes.push(match b {
                b'+' => b' ',
                b'%' => {
                    let digit = |b: Option<u8>| (b? as char).to_digit(16);
                    (digit(rest.next())? * 16 + digit(rest.next())?) as u8
                }
                b => b,
            });
        }
        String::from_utf8(bytes).ok()
    };
    form.split('&').filter(|f| !f.is_empty()).map(|f| f.split_once('=').unwrap_or((f, ""))).map(|(name, value)| Some((plain(name)?, plain(value)?))).collect()
}

/// The same for what comes after the `?` of an address.
pub fn asked(query: &str) -> Vec<(String, String)> {
    fields(query).unwrap_or_default()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl File {
    fn write(&self, all: &Mutex<Book>) {
        let _one = self.writing.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        self.waits.store(false, Relaxed);
        let copy = {
            let mut all = lock(all);
            drop_old(&mut all, now());
            all.clone()
        };
        let bytes = serde_json::to_vec_pretty(&copy).expect("plain text always encodes");
        // Never half a file, whatever happens in between.
        let new = self.path.with_extension("new");
        if let Err(error) = fs::write(&new, bytes).and_then(|()| fs::rename(&new, &self.path)) {
            eprintln!("reports: can't write {}: {error}", self.path.display());
        }
    }
}

/// Writes them down, away from the lobbies. How many came is written every few minutes, and once an hour everything is
/// looked through, as some of it gets too old.
fn keep(file: &File, all: &Mutex<Book>, orders: &Receiver<()>) {
    let mut written = Instant::now();
    loop {
        let asked = match orders.recv_timeout(Duration::from_secs(5 * 60)) {
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
            Err(_) => false,
            Ok(()) => {
                while orders.try_recv().is_ok() {}
                true
            }
        };
        if asked || file.waits.load(Relaxed) || written.elapsed() >= Duration::from_secs(DAY / 24) {
            file.write(all);
            written = Instant::now();
        }
    }
}

/// The password out of what a browser sends: `Basic`, and then `name:password` in base64. Any name will do.
pub fn password_in(header: &str) -> Option<Password> {
    let (kind, code) = header.split_once(' ')?;
    if !kind.eq_ignore_ascii_case("basic") {
        return None;
    }
    let mut bytes = Vec::new();
    let (mut bits, mut have) = (0u32, 0);
    for c in code.trim().trim_end_matches('=').bytes() {
        let six = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        (bits, have) = (bits << 6 | u32::from(six), have + 6);
        if have >= 8 {
            have -= 8;
            bytes.push((bits >> have) as u8);
            bits &= (1 << have) - 1;
        }
    }
    let both = String::from_utf8(bytes).ok()?;
    let password = Password(both.split_once(':')?.1.into());
    password.is_valid().then_some(password)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A folder of its own, and reports in it.
    pub fn open(name: &str) -> (PathBuf, Reports) {
        let folder = std::env::temp_dir().join(format!("zoomer-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let reports = Reports::open(&folder.join("boards.db"), Password("open sesame".into()), 0, None).unwrap();
        (folder, reports)
    }

    /// The clerk may still be writing.
    pub fn tidy(folder: &Path) {
        (0..200).any(|_| fs::remove_dir_all(folder).is_ok() || { std::thread::sleep(Duration::from_millis(10)); false });
    }

    pub fn report(at: u64, name: &str, who: Option<Who>) -> Report {
        Report {
            number: 0, at,
            lobby: "Fun".into(),
            why: Why::Hate.name().into(),
            about: Person::new(name, who),
            by: Person::new("Ann", Some([9; 16])),
            chat: vec![Said { name: name.into(), text: "something <b>bad".into(), theirs: true }],
            road: None, kind: None, dealt: false,
        }
    }

    fn written(folder: &Path, what: &str) {
        for _ in 0..200 {
            if fs::read_to_string(folder.join("reports.json")).is_ok_and(|t| t.contains(what)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{what} was never written");
    }

    #[test]
    fn reports_last_for_a_while_and_survive_a_restart() {
        let (folder, reports) = open("reports");
        let from = |n: usize| IpAddr::from([10, 0, (n / 250) as u8, (n % 250) as u8]);
        assert!(reports.add(from(0), report(now() - KEPT_FOR - 5, "Old", Some([7; 16]))) && reports.add(from(0), report(now(), "Bob", Some([7; 16]))));
        written(&folder, "Bob");
        let again = Reports::open(&folder.join("boards.db"), Password::default(), 0, None).unwrap().book();
        assert!(again.reports.len() == 1 && again.reports[0].about.name == "Bob" && again.reports[0].chat[0].theirs);
        let taken = (0..50).filter(|_| reports.add(from(1), report(now(), "Bob", Some([7; 16])))).count();
        assert_eq!(taken, A_DAY, "nobody pushes out the others");
        for n in 0..KEPT {
            reports.add(from(n + 2), report(now(), "Bob", Some([7; 16])));
        }
        assert_eq!(reports.book().reports.len(), KEPT);
        // How many played and what, without who. It is on the disk as soon as the server stops.
        (reports.counts(3, false), reports.counts(5, false), reports.counts(5, true), reports.played(1), reports.played(7), reports.played(1));
        reports.save();
        let days = Reports::open(&folder.join("boards.db"), Password::default(), 0, None).unwrap().book().days;
        assert_eq!(days, [Day { day: reports.today(), most: 5, came: 2, full: 1, played: vec![0, 2, 0, 0, 0, 0, 0, 1] }]);
        tidy(&folder);
    }

    #[test]
    fn buttons_only_work_from_the_page_and_do_what_they_say() {
        let (folder, reports) = open("buttons");
        let (who, key) = ([7; 16], reports.key.clone());
        let code = Code(who).to_string();
        for n in 0..3 {
            reports.add(IpAddr::from([10, 0, 0, n]), report(now(), "Bob", Some(who)));
        }
        reports.add(IpAddr::from([10, 0, 0, 9]), report(now(), "Nameless", None));
        // Without the key of this start of the server, nothing.
        assert_eq!(reports.read(&format!("code={code}&days=7&do=ban")), None);
        assert_eq!(reports.read(&format!("key={}&code={code}&days=7&do=ban", "0".repeat(32))), None);
        let press = |form: &str| reports.read(&format!("key={key}&{form}")).map(|(order, _)| reports.follow(&order));
        assert_eq!(press(&format!("code={code}&days=9&do=ban")), None, "no such choice");
        assert!(reports.banned(&who).is_none() && reports.muted(&who).is_none());
        // A mute never lasts longer than 30 days, and a ban says why and until when.
        let Some(Effect::Muted(_, muted)) = press(&format!("code={code}&days=0&do=mute&why=1")) else { panic!() };
        assert!(muted.says.starts_with("Muted for insults until ") && muted.until <= now() + 30 * DAY && reports.muted(&who) == Some(muted));
        let Some(Effect::Out(_, Refusal::BannedFor { why: 0, month: 1..=12, day: 1..=31 })) = press(&format!("code={code}&days=7&do=ban")) else { panic!() };
        assert!(reports.banned(&who).is_some() && reports.banned(&[8; 16]).is_none());
        assert_eq!(press(&format!("code={code}&days=0&do=ban")), Some(Effect::Out(who, Refusal::BannedFor { why: 0, month: 0, day: 0 })));
        let book = reports.book();
        assert!(book.bans.len() == 1 && book.reports.iter().filter(|r| r.dealt).count() == 3, "one ban deals with all three, and they stay to be looked up");
        assert_eq!(press(&format!("code={code}&do=unban")), Some(Effect::Nothing));
        assert_eq!(press(&format!("code={code}&do=unmute")), Some(Effect::Unmuted(who)));
        press(&format!("report={}&do=dismiss", book.reports[3].number));
        let book = reports.book();
        assert!(reports.banned(&who).is_none() && reports.muted(&who).is_none() && book.past.len() == 2 && book.reports.iter().all(|r| r.dealt));
        let done: Vec<_> = book.done.iter().map(|d| d.what.as_str()).collect();
        assert_eq!(done, ["Muted Bob for 30 days", "Banned Bob for 1 week", "Banned Bob for good", "Ended the ban of Bob", "Ended the mute of Bob", "Dismissed a report about Nameless"]);
        // What the owner types is one plain line, and a way back leads nowhere else.
        let read = |form: &str| reports.read(&format!("key={key}&{form}"));
        assert_eq!(read("do=ask&text=Back+in+5%20minutes%0D%0A%E2%80%AE%3Cb%3E"), Some((Order::Ask("Back in 5 minutes <b>".into()), None)));
        assert_eq!(read(&format!("do=send&text={}", "a".repeat(MAX_SAY + 1))), Some((Order::Send("a".repeat(MAX_SAY)), None)), "cut to a line of chat");
        assert_eq!(read("do=send&text=%ff"), None);
        assert_eq!(read("do=send&text=+"), None);
        assert_eq!(read("do=strike&record=5&name=Moss&back=records?course=1&mode=race").unwrap().1.as_deref(), Some("records?course=1"), "the form ends it at the first &");
        assert_eq!(read("do=strike&record=5&back=records%3Fcourse%3D1%26sure%3D5").unwrap().1.as_deref(), Some("records?course=1&sure=5"));
        for bad in ["//evil.example", "https%3A%2F%2Fevil.example", "records%3F%0D%0ASet-Cookie", "..%2Fhealth"] {
            assert_eq!(read(&format!("do=strike&record=5&back={bad}")).unwrap().1, None, "{bad}");
        }
        // Only one message every half minute.
        assert!(reports.may_send().is_ok() && reports.may_send().is_err_and(|left| (1..=30).contains(&left)));
        tidy(&folder);
    }

    #[test]
    fn a_file_of_0_5_1_still_opens() {
        let folder = std::env::temp_dir().join(format!("zoomer-old-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let code = Code([7; 16]).to_string();
        let (at, day) = (now() - 3600, now() / DAY);
        // As 0.5.1 wrote it: no mutes, nothing done, no matches, and the days of two weeks.
        let old = format!(
            r#"{{"reports": [{{"number": 4, "at": {at}, "lobby": "Friday golf", "why": "Insults", "about": {{"name": "Sam", "code": "{code}"}},
                "by": {{"name": "Mika", "code": null}}, "chat": [{{"name": "Sam", "text": "you all drive like garbage", "theirs": true}}]}}],
               "bans": [{{"name": "Grub", "code": "{code}", "why": "Hate", "until": null}}], "next": 5,
               "days": [{{"day": {}, "most": 9, "came": 31, "full": 0}}, {{"day": {day}, "most": 22, "came": 64, "full": 2}}]}}"#,
            day - 40
        );
        fs::write(folder.join("reports.json"), old).unwrap();
        let reports = Reports::open(&folder.join("boards.db"), Password::default(), 0, None).unwrap();
        reports.counts(4, false);
        let book = reports.book();
        assert!(book.reports.len() == 1 && book.reports[0].number == 4 && !book.reports[0].dealt && book.reports[0].road.is_none());
        assert!(book.bans.len() == 1 && book.bans[0].at == 0 && reports.banned(&[7; 16]) == Some(Refusal::BannedFor { why: 0, month: 0, day: 0 }));
        assert_eq!(book.days, [Day { day, most: 22, came: 65, full: 2, played: vec![] }], "only the last 28 days");
        assert!(!folder.join("reports.damaged").exists());
        // And the next report gets the next number.
        reports.add(IpAddr::from([10, 0, 0, 1]), report(now(), "Bob", None));
        assert_eq!(reports.book().reports[1].number, 5);
        tidy(&folder);
    }

    #[test]
    fn dates_and_passwords_are_read_right() {
        assert_eq!(calendar(0, 0), (1970, 1, 1, 0, 0));
        assert_eq!(calendar(1_709_210_096, 0), (2024, 2, 29, 12, 34));
        assert_eq!(calendar(1_798_675_199, 0), (2026, 12, 30, 23, 59));
        // An evening in Chicago is still the same day there.
        assert_eq!((calendar(1_798_675_199, -6 * 3600), date(1_798_675_199 + 3600, 0)), ((2026, 12, 30, 17, 59), "Dec 31".into()));
        let word = |s: &str| password_in(s).map(|p| p.0);
        assert_eq!(word("Basic b3duZXI6b3BlbiBzZXNhbWU=").as_deref(), Some("open sesame"));
        assert_eq!(word("basic Omk6ag==").as_deref(), Some("i:j"));
        for bad in ["", "Basic", "Basic ", "Bearer b3duZXI6b3Blbg==", "Basic !!!!", "Basic b3duZXI="] {
            assert_eq!(word(bad), None, "{bad}");
        }
    }
}
