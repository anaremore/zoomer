//! The connection itself, on its own thread, so the game never waits for it.

use std::{
    collections::{BTreeSet, VecDeque},
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use futures_util::{SinkExt, StreamExt};
use protocol::{
    Bump, Enter, Greeting, Hello, Hit, MAX_TO_CLIENT, Play, Refusal, Report, SHOVES_AT_ONCE, Shove, State, ToClient,
    ToServer,
};
use tokio::{
    net::TcpStream,
    sync::{
        Notify,
        mpsc::{UnboundedReceiver, UnboundedSender, error::TryRecvError, unbounded_channel},
    },
    time::{sleep, timeout},
};
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, client_async_tls_with_config,
    tungstenite::{self, Message, http::Uri, protocol::WebSocketConfig},
};

/// We keep trying to get back in for a little longer than the server keeps our place, since
/// it notices later that we are gone. It also says why when it is too late.
const LONGER: Duration = Duration::from_secs(3);
const CONNECT_TIME: Duration = Duration::from_secs(6);
/// A connection this quiet is dead: the server answers a ping every second.
const SILENCE: Duration = Duration::from_secs(5);
/// Don't add positions to a line that is stuck.
const STUCK: Duration = Duration::from_millis(1300);

pub enum Event {
    Welcome { you: u8, token: protocol::Token, room: protocol::Room, house: protocol::House },
    Message(ToClient, Instant),
    /// The connection dropped and we are trying to get it back.
    Lost,
    /// It is over. Holds the reason, in plain words.
    Ended(String),
    /// The server doesn't let us in.
    Refused(Refusal),
}

/// News of our own that hasn't been sent yet. Something newer replaces it.
#[derive(Default)]
struct Waiting {
    state: Option<State>,
    ball: Option<Report>,
    shoves: Vec<Shove>,
    hits: Vec<Hit>,
    bumps: Vec<(u16, Bump)>,
}

impl Waiting {
    fn is_empty(&self) -> bool {
        self.state.is_none() && self.ball.is_none() && self.shoves.is_empty() && self.hits.is_empty() && self.bumps.is_empty()
    }

    /// As much as fits in one message.
    fn take(&mut self, seen: u16) -> Play {
        let some = self.shoves.len().min(SHOVES_AT_ONCE);
        // The server takes nothing with a lower mark than it has heard, so what comes after a shove that stays waits too.
        let stays = self.shoves.get(some).map(|s| s.mark);
        let goes = |mark: u16| stays.is_none_or(|first| (mark.wrapping_sub(first) as i16) < 0);
        let (hits, bumps);
        (hits, self.hits) = std::mem::take(&mut self.hits).into_iter().partition(|h| goes(h.mark));
        (bumps, self.bumps) = std::mem::take(&mut self.bumps).into_iter().partition(|b| goes(b.0));
        Play {
            seen,
            state: self.state.take(),
            ball: self.ball.take(),
            shoves: self.shoves.drain(..some).collect(),
            hits,
            bumps,
        }
    }
}

#[derive(Default)]
struct Latest {
    waiting: Mutex<Waiting>,
    changed: Notify,
}

/// The time in a film, where it goes by in even steps however long each picture takes. None as long as there is no film.
static FILMED: Mutex<Option<Instant>> = Mutex::new(None);

pub fn film(now: Instant) {
    *FILMED.lock().unwrap() = Some(now);
}

/// What time it is for a server of our own.
fn now() -> Instant {
    FILMED.lock().unwrap().unwrap_or_else(Instant::now)
}

/// The time in a server of our own, which can stand still.
pub struct Pace(Mutex<(Duration, Option<Instant>)>);

impl Default for Pace {
    fn default() -> Self {
        Self(Mutex::new((server::Home::BEGINS, None)))
    }
}

impl Pace {
    /// Server time in seconds.
    pub fn at(&self, now: Instant) -> f64 {
        let (before, since) = *self.0.lock().unwrap();
        (before + since.map_or(Duration::ZERO, |s| now.saturating_duration_since(s))).as_secs_f64()
    }

    pub fn pause(&self, on: bool) {
        let it = &mut *self.0.lock().unwrap();
        if on == it.1.is_none() {
            return;
        }
        let now = now();
        it.0 += it.1.map_or(Duration::ZERO, |since| now.saturating_duration_since(since));
        it.1 = (!on).then_some(now);
    }
}

/// How often a server of our own moves on.
const AT_HOME: Duration = Duration::from_millis(8);

/// Runs a server in here until the player leaves.
fn keep_home(
    hello: Hello,
    setup: protocol::Setup,
    bots: protocol::Bots,
    pace: &Pace,
    mut inbox: UnboundedReceiver<ToServer>,
    latest: &Latest,
    tell: &Sender<Event>,
) -> Option<Event> {
    let mut home = match server::Home::open(hello, setup, bots) {
        Ok(home) => home,
        Err(why) => return Some(Event::Refused(why)),
    };
    pace.pause(false);
    let (mut seen, mut heard, mut greeted) = (0, false, false);
    loop {
        let time = self::now();
        let now = (pace.at(time) * 1e6) as u64;
        let mut done = home.work(now);
        loop {
            match inbox.try_recv() {
                Ok(message) => done = done.and(home.receive(now, message)),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return None,
            }
        }
        {
            let mut waiting = latest.waiting.lock().unwrap();
            if heard || !waiting.is_empty() {
                done = done.and(home.receive(now, ToServer::Play(waiting.take(seen))));
                heard = false;
            }
        }
        while let Some(bytes) = home.next() {
            if !std::mem::replace(&mut greeted, true) {
                let Ok(Greeting::Welcome { you, token, room, house }) = protocol::decode_greeting(&bytes) else { return None };
                let _ = tell.send(Event::Welcome { you, token, room, house });
                continue;
            }
            match protocol::decode_to_client(&bytes) {
                Ok(ToClient::Closed(why)) => return Some(Event::Refused(why)),
                Ok(message) => {
                    if let ToClient::News(news) = &message {
                        (seen, heard) = (news.number, true);
                    }
                    let _ = tell.send(Event::Message(message, time));
                }
                Err(error) => return Some(Event::Ended(error.text().into())),
            }
        }
        if let Err(why) = done {
            return Some(Event::Refused(why));
        }
        std::thread::sleep(AT_HOME);
    }
}

pub struct Link {
    messages: Option<UnboundedSender<ToServer>>,
    latest: Arc<Latest>,
    events: Mutex<Receiver<Event>>,
    thread: JoinHandle<()>,
}

impl Link {
    /// Pings carry the time since `base`.
    pub fn open(server: &str, hello: Hello, base: Instant) -> Self {
        let (messages, inbox) = unbounded_channel();
        let (tell, events) = channel();
        let latest = Arc::new(Latest::default());
        let mut worker = Worker {
            server: server.to_owned(),
            inbox,
            latest: latest.clone(),
            tell,
            base,
            place: None,
        };
        let thread = std::thread::Builder::new()
            .name("network".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
                let reason = match runtime {
                    Ok(runtime) => runtime.block_on(worker.run(hello)),
                    Err(error) => Some(Event::Ended(format!("Networking could not start: {error}"))),
                };
                if let Some(reason) = reason {
                    let _ = worker.tell.send(reason);
                }
            })
            .expect("threads can be started");
        Self { messages: Some(messages), latest, events: Mutex::new(events), thread }
    }

    /// To a server in this very game, for playing alone.
    pub fn home(hello: Hello, setup: protocol::Setup, bots: protocol::Bots, pace: Arc<Pace>) -> Self {
        let (messages, inbox) = unbounded_channel();
        let (tell, events) = channel();
        let latest = Arc::new(Latest::default());
        let theirs = latest.clone();
        let thread = std::thread::Builder::new()
            .name("home".into())
            .spawn(move || {
                if let Some(end) = keep_home(hello, setup, bots, &pace, inbox, &theirs, &tell) {
                    let _ = tell.send(end);
                }
            })
            .expect("threads can be started");
        Self { messages: Some(messages), latest, events: Mutex::new(events), thread }
    }

    /// Everything that happened since the last call.
    pub fn events(&self) -> Vec<Event> {
        self.events.lock().unwrap().try_iter().collect()
    }

    pub fn send(&self, message: ToServer) {
        if let Some(messages) = &self.messages {
            let _ = messages.send(message);
        }
    }

    /// Sends these as soon as possible, in place of older news about the same.
    pub fn play(&self, new: Play) {
        let mut w = self.latest.waiting.lock().unwrap();
        w.state = new.state.or(w.state);
        w.ball = new.ball.or(w.ball);
        for shove in new.shoves {
            w.shoves.retain(|s| s.vehicle != shove.vehicle);
            w.shoves.push(shove);
        }
        for hit in new.hits {
            w.hits.retain(|h| h.owner != hit.owner);
            w.hits.push(hit);
        }
        w.bumps.extend(new.bumps);
        // Only on a stuck connection, and then the old ones come too late anyway.
        let old = w.bumps.len().saturating_sub(SHOVES_AT_ONCE);
        w.bumps.drain(..old);
        self.latest.changed.notify_one();
    }

    /// Throws away what hasn't been sent.
    pub fn forget(&self) {
        *self.latest.waiting.lock().unwrap() = Waiting::default();
    }

    /// Dropping a link also leaves the room. This waits a moment for that to
    /// happen, for when the program is about to exit.
    pub fn close(mut self) {
        self.messages = None;
        let end = Instant::now() + Duration::from_millis(300);
        while !self.thread.is_finished() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

pub type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub enum End {
    /// The player left.
    Left,
    /// Worth trying again.
    Lost(String),
    Final(String),
    Refused(Refusal),
}

struct Worker {
    server: String,
    inbox: UnboundedReceiver<ToServer>,
    latest: Arc<Latest>,
    tell: Sender<Event>,
    base: Instant,
    /// Room code and secret token, for coming back.
    place: Option<(String, protocol::Token)>,
}

impl Worker {
    /// Returns how it ended, or None if the player left.
    async fn run(&mut self, mut hello: Hello) -> Option<Event> {
        let mut lost_at: Option<Instant> = None;
        let mut pause = Duration::ZERO;
        // How long to keep trying to get back in.
        let mut patience = Duration::ZERO;
        loop {
            let end = tokio::select! {
                end = connect(&self.server, &hello) => end,
                // Only happens when the player leaves: nothing else is sent before the welcome.
                _ = closed(&mut self.inbox) => return None,
            };
            let end = match end {
                Err(end) => end,
                Ok((socket, Greeting::Welcome { you, token, room, house })) => {
                    self.place = Some((room.code.clone(), token));
                    (lost_at, pause) = (None, Duration::ZERO);
                    patience = Duration::from_secs(house.reconnect.into()) + LONGER;
                    let _ = self.tell.send(Event::Welcome { you, token, room, house });
                    self.converse(socket).await
                }
                Ok((_, Greeting::Refused(why))) => End::Refused(why),
            };
            let reason = match end {
                End::Left => return None,
                End::Final(reason) => return Some(Event::Ended(reason)),
                End::Refused(why) => return Some(Event::Refused(why)),
                End::Lost(reason) => reason,
            };
            // The first connection gets one try.
            let Some((code, token)) = &self.place else { return Some(Event::Ended(reason)) };
            hello.enter = Enter::Resume { code: code.clone(), token: *token };
            if lost_at.is_none() {
                let _ = self.tell.send(Event::Lost);
            }
            if lost_at.get_or_insert_with(Instant::now).elapsed() > patience {
                return Some(Event::Ended("The connection to the server was lost.".into()));
            }
            tokio::select! {
                _ = sleep(pause) => {}
                _ = closed(&mut self.inbox) => return None,
            }
            pause = (pause * 2).clamp(Duration::from_millis(250), Duration::from_secs(2));
        }
    }

    async fn converse(&mut self, mut socket: Socket) -> End {
        let mut pings = 0;
        let mut next_ping = Instant::now();
        let mut heard = Instant::now();
        // The latest news we have, and how many we haven't confirmed.
        let (mut seen, mut unconfirmed) = (0, 0);
        loop {
            let outgoing = tokio::select! {
                incoming = socket.next() => {
                    let now = Instant::now();
                    if heard.elapsed() >= STUCK {
                        self.latest.changed.notify_one();
                    }
                    heard = now;
                    let bytes = match incoming {
                        Some(Ok(Message::Binary(bytes))) => bytes,
                        Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                        Some(Ok(_)) | Some(Err(_)) | None => return End::Lost(String::new()),
                    };
                    match protocol::decode_to_client(&bytes) {
                        Ok(ToClient::Closed(why)) => return End::Refused(why),
                        Ok(message) => {
                            if let ToClient::News(news) = &message {
                                seen = news.number;
                                unconfirmed += 1;
                            }
                            let echo = if let ToClient::Pong { server, .. } = &message { Some(*server) } else { None };
                            let _ = self.tell.send(Event::Message(message, now));
                            if let Some(server) = echo {
                                // From here, so that a slow picture doesn't make the connection look slow.
                                ToServer::Echo(server)
                            } else if unconfirmed < 16 {
                                // While driving, this goes along with our own news.
                                continue;
                            } else {
                                unconfirmed = 0;
                                ToServer::Play(Play { seen, ..Play::default() })
                            }
                        }
                        Err(error) => return End::Final(error.text().into()),
                    }
                }
                message = self.inbox.recv() => match message {
                    Some(message) => message,
                    None => {
                        let goodbye = async {
                            let bytes = protocol::encode(&ToServer::Leave);
                            socket.send(Message::Binary(bytes.into())).await?;
                            socket.close(None).await?;
                            // Hanging up while the server still talks could lose
                            // our goodbye, so wait for its own.
                            while let Some(Ok(_)) = socket.next().await {}
                            Ok::<_, tungstenite::Error>(())
                        };
                        let _ = timeout(Duration::from_secs(1), goodbye).await;
                        return End::Left;
                    }
                },
                _ = self.latest.changed.notified() => {
                    let mut waiting = self.latest.waiting.lock().unwrap();
                    if waiting.is_empty() || heard.elapsed() >= STUCK {
                        continue;
                    }
                    let play = waiting.take(seen);
                    if !waiting.is_empty() {
                        self.latest.changed.notify_one();
                    }
                    unconfirmed = 0;
                    ToServer::Play(play)
                }
                _ = sleep(next_ping.saturating_duration_since(Instant::now())) => {
                    if heard.elapsed() > SILENCE {
                        return End::Lost(String::new());
                    }
                    // A quick series first, to set the clock.
                    pings += 1;
                    let gap = if pings < 10 { 80 } else { 1000 };
                    next_ping = Instant::now() + Duration::from_millis(gap);
                    ToServer::Ping(self.base.elapsed().as_micros() as u64)
                }
            };
            let bytes = protocol::encode(&outgoing);
            match timeout(SILENCE, socket.send(Message::Binary(bytes.into()))).await {
                Ok(Ok(())) => {}
                _ => return End::Lost(String::new()),
            }
        }
    }
}

/// Waits until the player leaves, throwing away whatever they try to send.
async fn closed(inbox: &mut UnboundedReceiver<ToServer>) {
    while inbox.recv().await.is_some() {}
}

/// This computer, or one in the same home.
fn is_near(host: &str) -> bool {
    let at_home = |ip: std::net::Ipv4Addr| ip.is_private() || ip.is_loopback() || ip.is_link_local();
    host == "localhost" || host.parse().is_ok_and(at_home) || host == "::1"
}

/// Fills in what people leave out: `example.com` becomes `wss://example.com/play`. A server at home
/// has no certificate, and the port that every server has if nobody says: `192.168.1.5` becomes
/// `ws://192.168.1.5:8080/play`.
fn address(server: &str) -> Option<(Uri, String, u16)> {
    let server = server.trim();
    let (scheme, rest) = server.split_once("://").unwrap_or(("", server));
    let host = rest.split(['/', ':']).next()?;
    let local = is_near(host);
    let secure = match scheme.to_ascii_lowercase().as_str() {
        "wss" | "https" => true,
        "ws" | "http" => false,
        "" => !local,
        _ => return None,
    };
    let rest = rest.trim_end_matches('/');
    let path = if rest.contains('/') { "" } else { "/play" };
    let port = if scheme.is_empty() && rest == host && local { ":8080" } else { "" };
    let scheme = if secure { "wss" } else { "ws" };
    let uri: Uri = format!("{scheme}://{rest}{port}{path}").parse().ok()?;
    // A port that is none would quietly become the usual one.
    if rest.split('/').next()?.rsplit(']').next()?.contains(':') && uri.port_u16().is_none() {
        return None;
    }
    let host = uri.host()?.trim_matches(['[', ']']).to_owned();
    let port = uri.port_u16().unwrap_or(if secure { 443 } else { 80 });
    Some((uri, host, port))
}

/// Whether others on the way to this server can read along, as the player asked for that by
/// typing `ws://`. Within the same home nobody is on the way.
pub fn is_readable(server: &str) -> bool {
    address(server).is_some_and(|(uri, host, _)| uri.scheme_str() == Some("ws") && !is_near(&host))
}

/// How a server is called when a player signs that they are there: as they dialled it.
pub fn known_as(server: &str) -> Option<String> {
    let (uri, host, port) = address(server)?;
    Some(protocol::clean_address(&host, Some(port), uri.scheme_str() == Some("wss")))
}

fn tls() -> Connector {
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("the provider supports the default TLS versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    Connector::Rustls(Arc::new(config))
}

fn unreachable() -> End {
    End::Lost("Can't reach the server. Check its address and your internet connection.".into())
}

/// A server can have several addresses, and one that leads nowhere may take long to say so. So
/// after a moment the next one is tried as well, and whichever answers first is taken.
async fn reach(host: &str, port: u16) -> Option<TcpStream> {
    let mut waiting: VecDeque<_> = tokio::net::lookup_host((host, port)).await.ok()?.collect();
    // The other kind of address second.
    if let Some(other) = waiting.iter().position(|a| a.is_ipv4() != waiting[0].is_ipv4()) {
        waiting.swap(other, 1);
    }
    let mut tries = tokio::task::JoinSet::new();
    loop {
        if let Some(next) = waiting.pop_front() {
            tries.spawn(TcpStream::connect(next));
        }
        let patience = if waiting.is_empty() { CONNECT_TIME } else { Duration::from_millis(300) };
        match timeout(patience, tries.join_next()).await {
            Ok(Some(Ok(Ok(stream)))) => return Some(stream),
            // Nothing left to wait for.
            Ok(None) if waiting.is_empty() => return None,
            Err(_) if waiting.is_empty() => return None,
            _ => {}
        }
    }
}

/// Servers that have answered since the game was started, as they are typed.
static KNOWN: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// Opens a connection to one of the server's doors: `play` is in the address in
/// the settings, and the others are next to it.
pub async fn dial(server: &str, door: &str, largest: usize) -> Result<Socket, End> {
    let Some((uri, host, port)) = address(server).and_then(|(uri, host, port)| {
        let uri = uri.to_string();
        // A server that can say why and until when somebody is banned only does to a game that says it can read that.
        let uri = if door == "play" { format!("{uri}{}{}", if uri.contains('?') { '&' } else { '?' }, protocol::KNOWS) } else { format!("{}/{door}", uri.rsplit_once('/')?.0) };
        Some((uri.parse::<Uri>().ok()?, host, port))
    }) else {
        return Err(End::Final("The server address in the settings isn't valid.".into()));
    };
    let attempt = async {
        let stream = reach(&host, port).await.ok_or_else(unreachable)?;
        let _ = stream.set_nodelay(true);
        let limits = WebSocketConfig::default()
            .read_buffer_size(8192)
            .write_buffer_size(0)
            .max_message_size(Some(largest))
            .max_frame_size(Some(largest));
        let (socket, _) = client_async_tls_with_config(uri, stream, Some(limits), Some(tls()))
            .await
            .map_err(|error| match error {
                tungstenite::Error::Http(r) if r.status() == 429 => End::Lost(
                    "Too many connections from your address. Wait a minute and try again.".into(),
                ),
                // The proxy answers with these while the server restarts.
                tungstenite::Error::Http(r) if r.status().is_server_error() => unreachable(),
                // Or it knows of none for a moment, while the new one takes over.
                tungstenite::Error::Http(_) if KNOWN.lock().is_ok_and(|k| k.contains(server)) => End::Lost(protocol::Refusal::ShuttingDown.text().into()),
                tungstenite::Error::Http(_) => {
                    End::Final(protocol::Error::Malformed.text().into())
                }
                tungstenite::Error::Io(e) if e.kind() == std::io::ErrorKind::InvalidData => {
                    End::Lost("Can't make a secure connection to the server.".into())
                }
                _ => unreachable(),
            })?;
        if let Ok(mut known) = KNOWN.lock() {
            known.insert(server.into());
        }
        Ok(socket)
    };
    timeout(CONNECT_TIME, attempt).await.unwrap_or_else(|_| Err(unreachable()))
}

async fn connect(server: &str, hello: &Hello) -> Result<(Socket, Greeting), End> {
    let mut socket = dial(server, "play", MAX_TO_CLIENT).await?;
    let greet = async {
        let hello = protocol::encode_hello(hello);
        socket.send(Message::Binary(hello.into())).await.map_err(|_| unreachable())?;
        match socket.next().await {
            Some(Ok(Message::Binary(bytes))) => {
                protocol::decode_greeting(&bytes).map_err(|error| End::Final(error.text().into()))
            }
            _ => Err(unreachable()),
        }
    };
    let greeting = timeout(CONNECT_TIME, greet).await.unwrap_or_else(|_| Err(unreachable()))?;
    Ok((socket, greeting))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_was_stuck_sends_everything_in_order() {
        let shoves = (1..=12).map(|mark| Shove { mark, tick: 0, vehicle: mark, loose: Default::default() }).collect();
        let bumps = vec![(13, Bump { tick: 0, with: 1, push: (0, 0) })];
        let mut waiting = Waiting { shoves, bumps, ..Default::default() };
        let mut heard = Vec::new();
        while !waiting.is_empty() {
            let play = waiting.take(0);
            let mut marks: Vec<u16> = play.shoves.iter().map(|s| s.mark).chain(play.bumps.iter().map(|b| b.0)).collect();
            marks.sort();
            heard.extend(marks);
        }
        assert_eq!(heard, (1..=13).collect::<Vec<_>>());
    }

    #[test]
    fn an_address_needs_no_more_than_the_name() {
        let full = |typed: &str| address(typed).map(|(uri, _, port)| (uri.to_string(), port));
        let is = |uri: &str, port| Some((uri.to_owned(), port));
        for typed in ["golf.example.com", " golf.example.com/ ", "https://golf.example.com", "wss://golf.example.com/play"] {
            assert_eq!(full(typed), is("wss://golf.example.com/play", 443), "{typed}");
        }
        assert_eq!(full("golf.example.com:9000"), is("wss://golf.example.com:9000/play", 9000));
        assert_eq!(full("192.168.1.5"), is("ws://192.168.1.5:8080/play", 8080));
        assert_eq!(full("localhost:9000"), is("ws://localhost:9000/play", 9000));
        // Nothing goes over the internet unencrypted unless somebody asks for it.
        assert_eq!(full("8.8.8.8"), is("wss://8.8.8.8/play", 443));
        assert!(is_readable("ws://golf.example.com:8080") && is_readable("http://8.8.8.8"));
        assert!(!["golf.example.com", "192.168.1.5", "ws://localhost:9000", ""].into_iter().any(is_readable));
        for typed in ["", "golf:x", "golf:99999", "ftp://golf", "two words"] {
            assert_eq!(full(typed), None, "{typed}");
        }
    }
}
