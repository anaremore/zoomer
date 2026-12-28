//! A word to the owner's Discord when something needs them, if they gave the address of a webhook. Only ever how many
//! and how things are: never a name, a line of chat or an address. It has a thread of its own, so however slow Discord
//! is, no lobby waits for it.

use std::{
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream, ToSocketAddrs},
    sync::{Arc, Condvar, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use rustls::{RootCertStore, pki_types::ServerName};

const HOST: &str = "discord.com";
const WEBHOOKS: &str = "https://discord.com/api/webhooks/";
/// Between two notes, so that whatever happens the channel stays readable.
const EVERY: Duration = Duration::from_secs(60);
/// A full server is said again after this long at the soonest.
const FULL_AGAIN: Duration = Duration::from_secs(60 * 60);
/// For the connection, and for every bit that goes over it.
const PATIENCE: Duration = Duration::from_secs(10);

/// The part of a webhook's address that is its own. Whoever has it can write to the channel, so it is never shown.
#[derive(Clone, PartialEq)]
pub struct Hook(String);

impl std::fmt::Debug for Hook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a webhook")
    }
}

impl Hook {
    /// Only an address of Discord itself, with a number and a key and nothing after them.
    pub fn read(address: &str) -> Option<Self> {
        let (id, key) = address.strip_prefix(WEBHOOKS)?.split_once('/')?;
        let fine = !id.is_empty() && id.len() <= 24 && id.bytes().all(|b| b.is_ascii_digit())
            && !key.is_empty() && key.len() <= 128 && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        fine.then(|| Self(format!("/api/webhooks/{id}/{key}")))
    }
}

/// Where notes go.
pub struct Target {
    hook: Hook,
    /// Whose certificates count.
    roots: RootCertStore,
    /// In tests, a stand-in on this computer. It still has to show that it is `HOST`.
    at: Option<SocketAddr>,
}

impl Target {
    pub fn discord(hook: Hook) -> Self {
        Self { hook, roots: RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() }, at: None }
    }
}

#[derive(Default)]
struct Waiting {
    reports: u32,
    full: bool,
    boards: bool,
    /// When a full server was last said, and whether broken leaderboards have been.
    full_said: Option<Instant>,
    boards_said: bool,
    closed: bool,
}

impl Waiting {
    /// What there is to say, in one line.
    fn take(&mut self) -> Option<String> {
        let mut parts = Vec::new();
        match std::mem::take(&mut self.reports) {
            0 => {}
            1 => parts.push("1 new report".to_string()),
            n => parts.push(format!("{n} new reports")),
        }
        if std::mem::take(&mut self.full) {
            parts.push("The server is full".into());
        }
        if std::mem::take(&mut self.boards) {
            parts.push("Leaderboards can't be written".into());
        }
        (!parts.is_empty()).then(|| parts.join(". "))
    }
}

#[derive(Default)]
pub struct Notes {
    waiting: Mutex<Waiting>,
    changed: Condvar,
}

impl Notes {
    pub fn start(target: Target) -> io::Result<Arc<Self>> {
        Self::start_every(target, EVERY)
    }

    fn start_every(target: Target, every: Duration) -> io::Result<Arc<Self>> {
        let notes = Arc::new(Self::default());
        let theirs = notes.clone();
        std::thread::Builder::new().name("discord".into()).spawn(move || {
            crate::boards::step_back(19);
            theirs.work(&target, every);
        })?;
        Ok(notes)
    }

    fn waiting(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn note(&self, change: impl FnOnce(&mut Waiting)) {
        change(&mut self.waiting());
        self.changed.notify_one();
    }

    /// Somebody was reported.
    pub fn reported(&self) {
        self.note(|w| w.reports = w.reports.saturating_add(1));
    }

    /// Somebody found the server full.
    pub fn full(&self) {
        self.note(|w| {
            if w.full_said.is_none_or(|at| at.elapsed() >= FULL_AGAIN) {
                (w.full, w.full_said) = (true, Some(Instant::now()));
            }
        });
    }

    /// How the leaderboards are. Said once when they can't be written, and again only after they could.
    pub fn boards(&self, well: bool) {
        let mut w = self.waiting();
        if !well && !w.boards_said {
            w.boards = true;
            self.changed.notify_one();
        }
        w.boards_said = !well;
    }

    pub fn close(&self) {
        self.note(|w| w.closed = true);
    }

    fn work(&self, target: &Target, every: Duration) {
        let mut last: Option<Instant> = None;
        loop {
            let mut w = self.waiting();
            let text = loop {
                if w.closed {
                    return;
                }
                let wait = last.map_or(Duration::ZERO, |at| every.saturating_sub(at.elapsed()));
                let ready = w.reports > 0 || w.full || w.boards;
                w = match (ready, wait.is_zero()) {
                    (true, true) => break w.take(),
                    (true, false) => self.changed.wait_timeout(w, wait).unwrap_or_else(|poisoned| poisoned.into_inner()).0,
                    (false, _) => self.changed.wait(w).unwrap_or_else(|poisoned| poisoned.into_inner()),
                };
            };
            drop(w);
            last = Some(Instant::now());
            // Whether it arrived or not: nothing is tried again, and nothing is written down about it.
            if let Some(text) = text {
                let _ = send(target, &text);
            }
        }
    }
}

/// What goes to Discord. It can't call anybody, whatever is in it.
fn body(text: &str) -> String {
    serde_json::json!({ "content": text, "allowed_mentions": { "parse": [] } }).to_string()
}

fn send(target: &Target, text: &str) -> io::Result<()> {
    let addresses: Vec<SocketAddr> = match target.at {
        Some(at) => vec![at],
        None => (HOST, 443).to_socket_addrs()?.take(4).collect(),
    };
    let mut last = io::Error::other("no address");
    for address in addresses {
        let tcp = match TcpStream::connect_timeout(&address, PATIENCE) {
            Ok(tcp) => tcp,
            Err(error) => {
                last = error;
                continue;
            }
        };
        tcp.set_read_timeout(Some(PATIENCE))?;
        tcp.set_write_timeout(Some(PATIENCE))?;
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let config = rustls::ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions().map_err(io::Error::other)?;
        let config = config.with_root_certificates(target.roots.clone()).with_no_client_auth();
        let name = ServerName::try_from(HOST).map_err(io::Error::other)?;
        let tls = rustls::ClientConnection::new(Arc::new(config), name).map_err(io::Error::other)?;
        let mut stream = rustls::StreamOwned::new(tls, tcp);
        let body = body(text);
        let question = format!(
            "POST {} HTTP/1.1\r\nHost: {HOST}\r\nUser-Agent: zoomer-server\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            target.hook.0,
            body.len()
        );
        stream.write_all(question.as_bytes())?;
        stream.flush()?;
        // Whatever it answers, a little of it is enough to know that it has heard.
        let mut answer = [0; 64];
        let _ = stream.read(&mut answer)?;
        return Ok(());
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
    use std::{net::TcpListener, sync::mpsc};

    /// Made for these tests only, for a stand-in on this computer that calls itself discord.com. It opens nothing else.
    const CERTIFICATE: &[u8] = include_bytes!("standin/discord.der");
    const KEY: &[u8] = include_bytes!("standin/discord-key.der");

    /// A pretend Discord on this computer: what it was asked, one request after the other.
    fn stand_in() -> (Target, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = listener.local_addr().unwrap();
        let (tell, told) = mpsc::channel();
        std::thread::spawn(move || {
            let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
            let config = rustls::ServerConfig::builder_with_provider(provider).with_safe_default_protocol_versions().unwrap().with_no_client_auth();
            let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(KEY.to_vec()));
            let config = Arc::new(config.with_single_cert(vec![CertificateDer::from(CERTIFICATE.to_vec())], key).unwrap());
            for tcp in listener.incoming() {
                let Ok(tcp) = tcp else { return };
                tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                let mut stream = rustls::StreamOwned::new(rustls::ServerConnection::new(config.clone()).unwrap(), tcp);
                let (mut asked, mut part) = (Vec::new(), [0; 1024]);
                // Up to the end of the body, which is as long as the header says.
                let whole = |asked: &[u8]| {
                    let text = String::from_utf8_lossy(asked);
                    text.split_once("\r\n\r\n").is_some_and(|(head, body)| {
                        let length = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).and_then(|l| l.parse::<usize>().ok());
                        length.is_some_and(|length| body.len() >= length)
                    })
                };
                while !whole(&asked) {
                    match stream.read(&mut part) {
                        Ok(count) if count > 0 => asked.extend(&part[..count]),
                        _ => break,
                    }
                }
                let _ = stream.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
                stream.conn.send_close_notify();
                let _ = stream.flush();
                if tell.send(String::from_utf8_lossy(&asked).into_owned()).is_err() {
                    return;
                }
            }
        });
        let mut roots = RootCertStore::empty();
        roots.add(CertificateDer::from(CERTIFICATE.to_vec())).unwrap();
        let hook = Hook::read("https://discord.com/api/webhooks/123456/abc-DEF_789").unwrap();
        (Target { hook, roots, at: Some(at) }, told)
    }

    #[test]
    fn only_webhooks_of_discord_are_taken_and_never_shown() {
        let hook = Hook::read("https://discord.com/api/webhooks/123456/abc-DEF_789").unwrap();
        assert!(hook.0 == "/api/webhooks/123456/abc-DEF_789" && format!("{hook:?}") == "a webhook");
        for bad in [
            "",
            "http://discord.com/api/webhooks/1/a",
            "https://discord.com.example/api/webhooks/1/a",
            "https://discord.com@example.com/api/webhooks/1/a",
            "https://example.com/api/webhooks/1/a",
            "https://discord.com/api/webhooks/1",
            "https://discord.com/api/webhooks/1/",
            "https://discord.com/api/webhooks/x/a",
            "https://discord.com/api/webhooks/1/a/slack",
            "https://discord.com/api/webhooks/1/a?wait=true",
            "https://discord.com/api/webhooks/1/a\r\nHost: example.com",
            "https://discord.com/api/webhooks/../../users/1",
        ] {
            assert_eq!(Hook::read(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_note_says_how_many_and_nothing_else_and_pings_nobody() {
        let (target, asked) = stand_in();
        let notes = Notes::start_every(target, Duration::from_millis(300)).unwrap();
        notes.reported();
        let first = asked.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(first.starts_with("POST /api/webhooks/123456/abc-DEF_789 HTTP/1.1\r\nHost: discord.com\r\n"), "{first}");
        assert!(first.ends_with(r#"{"allowed_mentions":{"parse":[]},"content":"1 new report"}"#), "{first}");
        // Whatever happens in the meantime is one note, and no sooner than it may be.
        let began = Instant::now();
        (notes.reported(), notes.reported(), notes.full(), notes.full(), notes.boards(true), notes.boards(false), notes.boards(false));
        let second = asked.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(second.ends_with(r#""content":"2 new reports. The server is full. Leaderboards can't be written"}"#), "{second}");
        assert!(began.elapsed() >= Duration::from_millis(200), "{:?}", began.elapsed());
        // Neither is said again while it lasts.
        (notes.full(), notes.boards(false));
        assert!(asked.recv_timeout(Duration::from_millis(700)).is_err());
        notes.close();
    }

    #[test]
    fn a_discord_that_is_not_there_holds_nobody_up_and_a_wrong_one_hears_nothing() {
        // Nobody listens there.
        let gone = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let hook = Hook::read("https://discord.com/api/webhooks/1/a").unwrap();
        let notes = Notes::start_every(Target { hook: hook.clone(), roots: RootCertStore::empty(), at: Some(gone) }, Duration::ZERO).unwrap();
        let began = Instant::now();
        (0..1000).for_each(|_| notes.reported());
        assert!(began.elapsed() < Duration::from_millis(500));
        notes.close();
        // Somebody else who answers in its place is not believed: its certificate is none that we know.
        let (target, asked) = stand_in();
        assert!(send(&Target { roots: RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() }, ..target }, "1 new report").is_err());
        assert!(asked.recv_timeout(Duration::from_millis(300)).map_or(true, |heard| !heard.contains("POST")));
    }
}
