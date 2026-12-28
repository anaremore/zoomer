//! What players report about each other, for whoever runs the server. It is one small file next to
//! the leaderboards, and only whoever knows the password for it can read it, at `/reports`.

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

/// So many are kept, and for so long. It says so in docs/PRIVACY.md.
const KEPT: usize = 300;
const KEPT_FOR: u64 = 90 * DAY;
const DAY: u64 = 24 * 60 * 60;
/// From one address in a day, or somebody could push out what others say about them.
const A_DAY: usize = 10;
/// Lines of chat that go with one.
pub const LINES: usize = 10;

/// One player told by another.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    /// Seconds since 1970.
    pub at: u64,
    pub lobby: String,
    pub why: String,
    pub about: Person,
    pub by: Person,
    /// The last things said there, the newest last: who, and what.
    pub chat: Vec<(String, String)>,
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
    all: Arc<Mutex<Vec<Report>>>,
    /// When those from an address came, of the last day. In memory only.
    lately: Mutex<HashMap<IpAddr, Vec<u64>>>,
    /// The disk may be slow, and whoever reports holds up all lobbies.
    clerk: Sender<()>,
}

fn lock(all: &Mutex<Vec<Report>>) -> MutexGuard<'_, Vec<Report>> {
    all.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn drop_old(all: &mut Vec<Report>, now: u64) {
    all.retain(|r| r.at.saturating_add(KEPT_FOR) > now);
    let over = all.len().saturating_sub(KEPT);
    all.drain(..over);
}

impl Reports {
    /// In the same folder as the leaderboards.
    pub fn open(boards: &Path, password: Password) -> std::io::Result<Self> {
        let path = boards.with_file_name("reports.json");
        let mut all: Vec<Report> = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|error| {
                // It might be the only copy.
                let aside = path.with_extension("damaged");
                eprintln!("reports: {error}. The file is now {}", aside.display());
                let _ = fs::rename(&path, &aside);
                Vec::new()
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error),
        };
        drop_old(&mut all, now());
        let all = Arc::new(Mutex::new(all));
        let (clerk, orders) = channel();
        let theirs = all.clone();
        std::thread::Builder::new().name("reports".into()).spawn(move || keep(&path, &theirs, &orders))?;
        // What got too old while the server was off goes from the disk too.
        let _ = clerk.send(());
        Ok(Self { password, all, lately: Mutex::default(), clerk })
    }

    /// False if there were too many from there today.
    pub fn add(&self, from: IpAddr, report: Report) -> bool {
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
        lock(&self.all).push(report);
        let _ = self.clerk.send(());
        true
    }

    /// Everything there is, the newest first.
    pub fn page(&self) -> String {
        let mut all = lock(&self.all);
        drop_old(&mut all, now());
        let mut page = match all.len() {
            0 => "No reports.\n".into(),
            1 => "1 report\n".into(),
            n => format!("{n} reports, the newest first\n"),
        };
        for r in all.iter().rev() {
            let person = |p: &Person| match &p.code {
                Some(code) => format!("{}   {code}", p.name),
                None => format!("{}   (has not shown who they are)", p.name),
            };
            page += &format!("\n{}   {}   in \"{}\"\n", date(r.at), r.why, r.lobby);
            page += &format!("  about  {}\n  by     {}\n", person(&r.about), person(&r.by));
            for (name, text) in &r.chat {
                page += &format!("    {name}: {text}\n");
            }
        }
        page
    }
}

/// Writes them down, away from the lobbies. Those that are old go once a day, also if there are no new ones.
fn keep(path: &PathBuf, all: &Mutex<Vec<Report>>, orders: &Receiver<()>) {
    loop {
        match orders.recv_timeout(std::time::Duration::from_secs(DAY)) {
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
            _ => while orders.try_recv().is_ok() {},
        }
        let bytes = {
            let mut all = lock(all);
            drop_old(&mut all, now());
            serde_json::to_vec_pretty(&*all).expect("plain text always encodes")
        };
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

    #[test]
    fn reports_last_for_a_while_and_survive_a_restart() {
        let folder = std::env::temp_dir().join(format!("zoomer-reports-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let boards = folder.join("boards.db");
        let report = |at: u64, name: &str| Report {
            at,
            lobby: "Fun".into(),
            why: protocol::Why::Hate.name().into(),
            about: Person::new(name, None),
            by: Person::new("Ann", Some([7; 16])),
            chat: vec![(name.into(), "something bad".into())],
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
        let page = open().page();
        assert!(page.starts_with("1 report\n") && page.contains("Bob: something bad") && !page.contains("Old"), "{page}");
        assert!(page.contains(&Code([7; 16]).to_string()));
        let taken = (0..50).filter(|_| reports.add(from(1), report(now(), "Bob"))).count();
        assert_eq!(taken, A_DAY, "nobody pushes out the others");
        for n in 0..KEPT {
            reports.add(from(n + 2), report(now(), "Bob"));
        }
        assert!(reports.page().starts_with(&format!("{KEPT} reports")));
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
