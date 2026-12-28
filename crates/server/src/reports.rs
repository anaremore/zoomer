//! What players report about each other, for whoever runs the server, and whom they banned for it. It is
//! one small file next to the leaderboards, with how many played on each day. Only whoever knows the password for it sees the page, `/reports`.

use std::{
    collections::HashMap,
    fs,
    net::IpAddr,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard,
        mpsc::{Receiver, Sender, channel},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use identity::friends::Code;
use protocol::{Password, Who};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

/// So many are kept, and for so long. It says so in docs/PRIVACY.md.
const KEPT: usize = 1000;
const KEPT_FOR: u64 = 90 * DAY;
const DAY: u64 = 24 * 60 * 60;
const DAYS: usize = 14;
/// From one address in a day, or somebody could push out what others say about them.
const A_DAY: usize = 10;
/// Lines of chat that go with one.
pub const LINES: usize = 10;

/// Everything that is in the file.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Book {
    reports: Vec<Report>,
    bans: Vec<Ban>,
    /// The number of the next report.
    next: u64,
    #[serde(default)]
    days: Vec<Day>,
}

/// How much was going on. Only ever numbers, and nobody's name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Day {
    /// Since 1970.
    day: u64,
    /// People in lobbies at once.
    most: usize,
    /// How often somebody came into a lobby.
    came: u32,
    /// How often somebody couldn't, as the server was full.
    full: u32,
}

/// What is going on right now.
pub struct Now {
    pub players: usize,
    pub lobbies: usize,
    pub bots: usize,
    pub most: usize,
}

/// Somebody who can't come into any lobby here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Ban {
    /// What they were called then.
    name: String,
    code: String,
    why: String,
    /// Seconds since 1970. None is for good.
    until: Option<u64>,
}

/// What a button on the page does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// Dealt with: the report goes.
    Done(u64),
    /// Whoever this report is about, for so many days. 0 is for good.
    Ban(u64, u64),
    /// By the place in the list, and the code, as the list may have changed meanwhile.
    Unban([u8; 16]),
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
    since: u64,
    /// Goes along with every button, so that no other page can press one in the owner's browser.
    key: String,
    all: Arc<Mutex<Book>>,
    /// When those from an address came, of the last day. In memory only.
    lately: Mutex<HashMap<IpAddr, Vec<u64>>>,
    /// The disk may be slow, and whoever reports holds up all lobbies.
    clerk: Sender<()>,
}

fn lock(all: &Mutex<Book>) -> MutexGuard<'_, Book> {
    all.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn drop_old(all: &mut Book, now: u64) {
    all.reports.retain(|r| r.at.saturating_add(KEPT_FOR) > now);
    let over = all.reports.len().saturating_sub(KEPT);
    all.reports.drain(..over);
    all.bans.retain(|b| b.until.is_none_or(|until| until > now));
}

impl Reports {
    /// Whether there may be some from before.
    pub fn any(boards: &Path) -> bool {
        boards.with_file_name("reports.json").exists()
    }

    /// In the same folder as the leaderboards.
    pub fn open(boards: &Path, password: Password) -> std::io::Result<Self> {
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
        let theirs = all.clone();
        std::thread::Builder::new().name("reports".into()).spawn(move || keep(&path, &theirs, &orders))?;
        // What got too old while the server was off goes from the disk too.
        let _ = clerk.send(());
        Ok(Self { password, since: now(), key: hex(&crate::rooms::random::<16>()), all, lately: Mutex::default(), clerk })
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
        true
    }

    /// Somebody came into a lobby, or found the server full. `players`: how many are here now.
    pub fn counts(&self, players: usize, full: bool) {
        let today = now() / DAY;
        let days = &mut lock(&self.all).days;
        if days.last().is_none_or(|d| d.day != today) {
            days.push(Day { day: today, ..Day::default() });
            let over = days.len().saturating_sub(DAYS);
            days.drain(..over);
        }
        let day = days.last_mut().expect("just made");
        day.most = day.most.max(players);
        *if full { &mut day.full } else { &mut day.came } += 1;
    }

    pub fn is_banned(&self, who: &Who) -> bool {
        let (code, now) = (Code(*who).to_string(), now());
        lock(&self.all).bans.iter().any(|b| b.code == code && b.until.is_none_or(|until| until > now))
    }

    /// What somebody pressed on the page, or None if it doesn't come from there.
    pub fn read(&self, form: &str) -> Option<Order> {
        let field = |name: &str| form.split('&').find_map(|f| f.split_once('=').filter(|(n, _)| *n == name)).map(|(_, v)| v);
        if !bool::from(field("key")?.as_bytes().ct_eq(self.key.as_bytes())) {
            return None;
        }
        let number = |name: &str| field(name)?.parse::<u64>().ok();
        match field("do")? {
            "done" => Some(Order::Done(number("report")?)),
            "ban" => Some(Order::Ban(number("report")?, number("days").filter(|d| *d <= 3650)?)),
            "unban" => Some(Order::Unban(Code::read(field("code")?)?.0)),
            _ => None,
        }
    }

    /// Does it, and says who has to leave.
    pub fn follow(&self, order: Order) -> Option<Who> {
        let mut all = lock(&self.all);
        let mut out = None;
        match order {
            Order::Done(number) => all.reports.retain(|r| r.number != number),
            Order::Unban(who) => {
                let code = Code(who).to_string();
                all.bans.retain(|b| b.code != code);
            }
            Order::Ban(number, days) => {
                let report = all.reports.iter().find(|r| r.number == number)?;
                let code = report.about.code.clone()?;
                let until = (days > 0).then(|| now() + days * DAY);
                let ban = Ban { name: report.about.name.clone(), code: code.clone(), why: report.why.clone(), until };
                all.bans.retain(|b| b.code != code);
                all.bans.push(ban);
                out = Code::read(&code).map(|c| c.0);
            }
        }
        drop(all);
        let _ = self.clerk.send(());
        out
    }

    /// Everything there is, the newest first, as a page with buttons. All that players wrote goes through `safe`.
    pub fn page(&self, here: &Now) -> String {
        // Of a copy: whoever wants to know if somebody is banned holds up all lobbies meanwhile.
        let all = {
            let mut all = lock(&self.all);
            drop_old(&mut all, now());
            all.clone()
        };
        let mut about = HashMap::<&str, u32>::new();
        all.reports.iter().filter_map(|r| r.about.code.as_deref()).for_each(|code| *about.entry(code).or_default() += 1);
        let key = &self.key;
        let count = match all.reports.len() {
            0 => "No reports".into(),
            1 => "1 report".into(),
            n => format!("{n} reports"),
        };
        let mut page = format!(
            "{HEAD}<h1>{} of {} players</h1><p class=dim>In {} lobbies, with {} bots. Zoomer {}, running since {}.</p>",
            here.players, here.most, here.lobbies, here.bots, env!("CARGO_PKG_VERSION"), date(self.since)
        );
        if !all.days.is_empty() {
            page += "<table><tr><th>Day (UTC)<th>Most at once<th>Joined a lobby<th>Found it full</tr>";
            for d in all.days.iter().rev() {
                page += &format!("<tr><td>{}<td>{}<td>{}<td>{}</tr>", &date(d.day * DAY)[..10], d.most, d.came, d.full);
            }
            page += "</table>";
        }
        page += &format!("<h1>{count}</h1>");
        if all.reports.len() >= KEPT {
            page += "<p class=dim>The list is full, so older ones may be missing.</p>";
        }
        for r in all.reports.iter().rev() {
            let person = |p: &Person| match &p.code {
                Some(code) => format!("<b>{}</b> <code>{}</code>", safe(&p.name), safe(code)),
                None => format!("<b>{}</b> <span class=dim>has not shown a friend code</span>", safe(&p.name)),
            };
            let same = r.about.code.as_deref().map_or(0, |code| about[code]);
            let often = if same > 1 { format!(" <span class=hot>{same} reports</span>") } else { String::new() };
            let banned = r.about.code.is_some() && all.bans.iter().any(|b| Some(&b.code) == r.about.code.as_ref());
            page += &format!(
                "<article><h2>{}</h2><p class=dim>{}, lobby \"{}\"</p><p>About {}{often}</p><p>By {}</p>",
                safe(&r.why), date(r.at), safe(&r.lobby), person(&r.about), person(&r.by)
            );
            if r.chat.is_empty() {
                page += "<p class=dim>Nobody had written anything.</p>";
            }
            for l in &r.chat {
                page += &format!("<p class={}><b>{}</b> {}</p>", if l.theirs { "theirs" } else { "line" }, safe(&l.name), safe(&l.text));
            }
            let n = r.number;
            page += &format!("<form method=post><input type=hidden name=key value={key}><input type=hidden name=report value={n}>");
            page += match (&r.about.code, banned) {
                (_, true) => "<span class=hot>Banned</span>",
                (None, _) => "<span class=dim>Without a friend code nobody can be banned.</span>",
                _ => "<select name=days aria-label=\"For how long\"><option value=1>1 day<option value=7 selected>1 week<option value=30>30 days\
                      <option value=0>For good</select><button name=do value=ban>Ban</button>",
            };
            page += "<button name=do value=done>Done, delete it</button></form></article>";
        }
        page += "<h1>Banned</h1>";
        if all.bans.is_empty() {
            page += "<p class=dim>Nobody.</p>";
        }
        for b in all.bans.iter().rev() {
            let until = b.until.map_or("for good".into(), |at| format!("until {}", date(at)));
            page += &format!(
                "<article><p><b>{}</b> <code>{}</code></p><p class=dim>{}, {until}</p><form method=post><input type=hidden name=key value={key}>\
                 <input type=hidden name=code value=\"{}\"><button name=do value=unban>Let them play again</button></form></article>",
                safe(&b.name), safe(&b.code), safe(&b.why), safe(&b.code)
            );
        }
        page
    }
}

const HEAD: &str = "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>Reports</title><style>\
    body{background:#241b3a;color:#fff3dc;font:16px/1.5 system-ui,sans-serif;max-width:720px;margin:24px auto;padding:0 16px;overflow-wrap:anywhere}\
    h1{margin:32px 0 12px}h2{margin:0;font-size:20px}p{margin:4px 0}article{background:#332850;padding:16px;margin:0 0 16px;border-radius:6px}\
    table{border-spacing:0;margin-top:12px}td,th{text-align:left;padding:2px 24px 2px 0;font-weight:400}th{color:#b9acd0}\
    .dim{color:#b9acd0}.hot{color:#ffb52e}code{color:#b9acd0;font-size:14px}.line,.theirs{padding-left:12px;border-left:3px solid #55467a}\
    .theirs{border-color:#ffb52e}form{margin-top:12px;display:flex;flex-wrap:wrap;gap:10px;align-items:center}\
    button,select{font:inherit;padding:8px 14px;border:0;border-radius:4px;background:#fff3dc;color:#241b3a}button[value=ban]{background:#ffb52e}</style>";

/// Whatever a player wrote, so that it is only ever text on a page.
fn safe(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '"' => out += "&quot;",
            '\'' => out += "&#39;",
            c => out.push(c),
        }
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Writes them down, away from the lobbies. Once an hour also if there are no new ones: some get too old, and people have come.
fn keep(path: &PathBuf, all: &Mutex<Book>, orders: &Receiver<()>) {
    loop {
        match orders.recv_timeout(std::time::Duration::from_secs(DAY / 24)) {
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
            _ => while orders.try_recv().is_ok() {},
        }
        let copy = {
            let mut all = lock(all);
            drop_old(&mut all, now());
            all.clone()
        };
        let bytes = serde_json::to_vec_pretty(&copy).expect("plain text always encodes");
        // Never half a file, whatever happens in between.
        let new = path.with_extension("new");
        if let Err(error) = fs::write(&new, bytes).and_then(|()| fs::rename(&new, path)) {
            eprintln!("reports: can't write {}: {error}", path.display());
        }
    }
}

/// 2026-12-27 18:05 UTC
fn date(at: u64) -> String {
    let (days, rest) = ((at / DAY) as i64, at % DAY);
    // Howard Hinnant's way to count in years that begin in March.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day = z.rem_euclid(146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let (d, m) = (day - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    let y = year + era * 400 + i64::from(m <= 2);
    format!("{y}-{m:02}-{d:02} {:02}:{:02} UTC", rest / 3600, rest / 60 % 60)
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
mod tests {
    use super::*;

    const HERE: Now = Now { players: 3, lobbies: 2, bots: 1, most: 100 };

    #[test]
    fn reports_last_for_a_while_and_survive_a_restart() {
        let folder = std::env::temp_dir().join(format!("zoomer-reports-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let boards = folder.join("boards.db");
        let report = |at: u64, name: &str| Report {
            number: 0, at,
            lobby: "Fun".into(),
            why: protocol::Why::Hate.name().into(),
            about: Person::new(name, Some([7; 16])),
            by: Person::new("Ann", Some([7; 16])),
            chat: vec![Said { name: name.into(), text: "something <b>bad".into(), theirs: true }],
        };
        let open = || Reports::open(&boards, Password("open sesame".into())).unwrap();
        let reports = open();
        let from = |n: usize| IpAddr::from([10, 0, (n / 250) as u8, (n % 250) as u8]);
        assert!(reports.add(from(0), report(now() - KEPT_FOR - 5, "Old")) && reports.add(from(0), report(now(), "Bob")));
        for _ in 0..200 {
            if fs::read_to_string(folder.join("reports.json")).is_ok_and(|t| t.contains("Bob")) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let page = open().page(&HERE);
        assert!(page.contains("<h1>1 report</h1>") && page.contains("something &lt;b&gt;bad") && !page.contains("Old"), "{page}");
        assert!(page.contains(&Code([7; 16]).to_string()));
        let taken = (0..50).filter(|_| reports.add(from(1), report(now(), "Bob"))).count();
        assert_eq!(taken, A_DAY, "nobody pushes out the others");
        for n in 0..KEPT {
            reports.add(from(n + 2), report(now(), "Bob"));
        }
        assert!(reports.page(&HERE).contains(&format!("<h1>{KEPT} reports</h1>")));
        // How many played, without who.
        (reports.counts(3, false), reports.counts(5, false), reports.counts(5, true));
        assert!(reports.page(&HERE).contains("<td>5<td>2<td>1</tr>"));
        // The buttons, which only work from the page itself.
        let (who, key) = ([7; 16], &reports.key);
        let last = lock(&reports.all).reports.last().unwrap().number;
        assert_eq!(reports.read(&format!("report={last}&days=7&do=ban")), None);
        assert_eq!(reports.read(&format!("key={}&report={last}&days=7&do=ban", "0".repeat(32))), None);
        let ban = reports.read(&format!("key={key}&report={last}&days=7&do=ban")).unwrap();
        assert!(!reports.is_banned(&who));
        assert_eq!(reports.follow(ban), Some(who));
        assert!(reports.is_banned(&who) && !reports.is_banned(&[8; 16]) && reports.page(&HERE).contains("Let them play again"));
        let code = Code(who).to_string();
        reports.follow(reports.read(&format!("key={key}&code={code}&do=unban")).unwrap());
        reports.follow(reports.read(&format!("key={key}&report={last}&do=done")).unwrap());
        assert!(!reports.is_banned(&who) && reports.page(&HERE).contains(&format!("<h1>{} reports</h1>", KEPT - 1)));
        // The clerk may still be writing.
        (0..200).any(|_| fs::remove_dir_all(&folder).is_ok() || { std::thread::sleep(std::time::Duration::from_millis(10)); false });
    }

    #[test]
    fn dates_and_passwords_are_read_right() {
        assert_eq!(date(0), "1970-01-01 00:00 UTC");
        assert_eq!(date(1_709_210_096), "2024-02-29 12:34 UTC");
        assert_eq!(date(1_798_675_199), "2026-12-30 23:59 UTC");
        let word = |s: &str| password_in(s).map(|p| p.0);
        assert_eq!(word("Basic b3duZXI6b3BlbiBzZXNhbWU=").as_deref(), Some("open sesame"));
        assert_eq!(word("basic Omk6ag==").as_deref(), Some("i:j"));
        for bad in ["", "Basic", "Basic ", "Bearer b3duZXI6b3Blbg==", "Basic !!!!", "Basic b3duZXI="] {
            assert_eq!(word(bad), None, "{bad}");
        }
    }
}
