//! Sockets: the health check, the WebSocket handshake and each player's connection.

use std::{
    io::{Error, ErrorKind},
    net::{IpAddr, SocketAddr},
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use futures_util::{SinkExt, StreamExt};
use protocol::{Enter, Flow, Gate, Greeting, MAX_ASK, MAX_REPLY, MAX_TO_SERVER, MAX_VOICE, MAX_WISH, Refusal, ToServer};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Semaphore,
    task::JoinSet,
    time::{sleep, timeout},
};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{
        self, Message,
        handshake::{
            machine::TryParse,
            server::{Request, create_response, write_response},
        },
        protocol::{Role, WebSocketConfig},
    },
};

use crate::{
    bots::{Crew, Hired},
    Config,
    boards::Boards,
    friends::{self, Friends},
    limits::{Addresses, Bucket, is_cloudflare},
    outbox::{Next, Outbox},
    reports::{Now, Reports, password_in},
    rooms::{Rooms, is_password},
};

const MAX_REQUEST: usize = 8 * 1024;
/// A button on the page with the reports sends a few words.
const MOST_FORM: usize = 1024;
/// How long a server that stops waits for everyone to hang up. Nobody does in tests.
const GOODBYE: Duration = if cfg!(test) { Duration::from_millis(50) } else { Duration::from_secs(3) };
const HANDSHAKE_TIME: Duration = Duration::from_secs(5);
/// Messages per second, and how many may arrive at once after a hiccup.
const MESSAGE_RATE: f64 = 250.0;
const MESSAGE_BURST: f64 = 600.0;
/// Messages over the limit before the connection is closed.
const MAX_EXCESS: u32 = 500;

/// The list of lobbies is made anew this often at most, however many look at it.
const LIST_EVERY: Duration = Duration::from_secs(1);
/// It is sent again after this long even if nothing changed. Proxies cut
/// connections that are silent for a minute or two.
const LIST_AGAIN: Duration = Duration::from_secs(20);

/// Connections to the leaderboards, all together and from one address. They are apart from
/// those for playing, so that a flood of them keeps nobody out of a match.
const MOST_DESKS: usize = 128;
const DESKS_EACH: usize = 4;

/// The same for connections to friends, which every game has while it runs.
const MOST_GUESTS: usize = 1000;
const GUESTS_EACH: usize = 8;
/// Connections from one address that haven't said yet what they want.
const KNOCKS_EACH: usize = 20;
/// How often the server looks where everyone is, for their friends.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// How often the server moves the traffic of its matches along.
const TRAFFIC_EVERY: Duration = Duration::from_millis(16);

struct Server {
    config: Config,
    rooms: Mutex<Rooms>,
    addresses: Arc<Addresses>,
    /// Connections that haven't said yet what they want.
    knocking: Arc<Addresses>,
    /// What `/health` said last, and when.
    health: Mutex<Option<(Instant, String)>>,
    began: Instant,
    /// The list of lobbies as last sent, and when it was made.
    list: Mutex<Option<(Instant, Arc<Vec<u8>>)>>,
    boards: Option<Boards>,
    reports: Option<Arc<Reports>>,
    desks: Semaphore,
    readers: Arc<Addresses>,
    friends: Friends,
    porch: Semaphore,
    guests: Arc<Addresses>,
}

impl Server {
    /// Microseconds since a minute before the server started. This is the clock players follow, and a meet
    /// has been going on for a while when it begins, also right after a start of the server.
    fn now(&self) -> u64 {
        60_000_000 + self.began.elapsed().as_micros() as u64
    }

    fn rooms(&self) -> std::sync::MutexGuard<'_, Rooms> {
        // A bug in one room must not take the others down with it.
        self.rooms.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn outside(&self, gate: Gate) -> Arc<Vec<u8>> {
        Arc::new(protocol::encode_lobbies(&self.rooms().outside(gate)))
    }

    fn list(&self) -> Arc<Vec<u8>> {
        let mut list = self.list.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((_, bytes)) = list.as_ref().filter(|l| l.0.elapsed() < LIST_EVERY) {
            return bytes.clone();
        }
        let bytes = Arc::new(protocol::encode_lobbies(&self.rooms().list()));
        *list = Some((Instant::now(), bytes.clone()));
        bytes
    }
}

/// Serves until `shutdown` completes, then says goodbye to everyone.
pub async fn run(
    listener: TcpListener,
    config: Config,
    shutdown: impl Future<Output = ()>,
) -> std::io::Result<()> {
    let boards = config.boards.as_deref().map(|path| Boards::open(path, config.address.clone(), config.strike.clone()));
    let tray = boards.as_ref().map(|b| b.tray.clone());
    // Those of friends come on top, so that they take none away from playing.
    let slots = Arc::new(Semaphore::new(config.max_connections.saturating_add(MOST_GUESTS)));
    let (crew, hired) = std::sync::mpsc::channel();
    let reports = match &config.boards {
        // Those from before still go after their 90 days if no more are taken.
        Some(path) if !config.reports.0.is_empty() || Reports::any(path) => Some(Arc::new(Reports::open(path, config.reports.clone())?)),
        _ => None,
    };
    let taken = reports.clone().filter(|_| !config.reports.0.is_empty());
    let mut rooms = Rooms::new(config.clone()).with_boards(tray).with_reports(taken);
    if config.max_bots > 0 {
        rooms = rooms.with_crew(crew);
    }
    let server = Arc::new(Server {
        rooms: Mutex::new(rooms),
        friends: Friends::new(config.address.clone()),
        porch: Semaphore::new(MOST_GUESTS),
        guests: Arc::default(),
        config,
        addresses: Arc::default(),
        knocking: Arc::default(),
        health: Mutex::default(),
        began: Instant::now(),
        list: Mutex::default(),
        boards,
        reports,
        desks: Semaphore::new(MOST_DESKS),
        readers: Arc::default(),
    });
    let weak = Arc::downgrade(&server);
    std::thread::Builder::new().name("bots".into()).spawn(move || drive_bots(&hired, &weak))?;
    let mut tasks = JoinSet::new();
    let looking = tokio::spawn({
        let server = server.clone();
        async move {
            loop {
                sleep(LOOK_EVERY).await;
                server.friends.tick(&server.rooms, server.boards.as_ref());
            }
        }
    });
    let mut clock = tokio::time::interval(TRAFFIC_EVERY);
    clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    tokio::pin!(shutdown);
    loop {
        tokio::select! {
            _ = &mut shutdown => break,
            due = clock.tick() => {
                let start = Instant::now();
                let now = server.now();
                let playing = {
                    let mut rooms = server.rooms();
                    let playing = rooms.tick(now);
                    let boards = server.boards.as_ref().is_some_and(Boards::is_open);
                    if server.config.door.as_ref().is_some_and(|d| d.may_close(rooms.count().1, boards)) {
                        // Nobody gets in between the last look and this.
                        rooms.close_all();
                        break;
                    }
                    playing
                };
                if let Some(boards) = &server.boards {
                    boards.pulse.beat(start.saturating_duration_since(due.into_std()), start.elapsed(), playing);
                }
            }
            Some(_) = tasks.join_next() => {}
            accepted = listener.accept() => match accepted {
                Ok((stream, address)) => {
                    // Over the limit the connection is simply dropped.
                    if let Ok(slot) = slots.clone().try_acquire_owned() {
                        let server = server.clone();
                        tasks.spawn(async move {
                            let _ = serve(server, stream, address).await;
                            drop(slot);
                        });
                    }
                }
                // Usually out of file handles. Don't spin.
                Err(_) => sleep(Duration::from_millis(50)).await,
            },
        }
    }
    drop(listener);
    looking.abort();
    server.rooms().close_all();
    let everyone = async { while tasks.join_next().await.is_some() {} };
    let _ = timeout(GOODBYE, everyone).await;
    if let Some(boards) = &server.boards {
        boards.close();
    }
    Ok(())
}

/// Sleeps as long as there are no bots, and ends with the server.
fn drive_bots(hired: &std::sync::mpsc::Receiver<Hired>, server: &Weak<Server>) {
    crate::boards::step_back(5);
    let mut crew = Crew::default();
    loop {
        if crew.is_empty() {
            let Ok(first) = hired.recv() else { return };
            crew.hire(first);
        }
        hired.try_iter().for_each(|h| crew.hire(h));
        let Some(server) = server.upgrade() else { return };
        let wait = crew.work(
            server.now(),
            |key, message| server.rooms().receive(server.now(), key, message),
            |key| server.rooms().dismiss(server.now(), key),
        );
        drop(server);
        let before = Instant::now();
        std::thread::sleep(wait);
        crew.overslept(before.elapsed().saturating_sub(wait));
    }
}

async fn serve(
    server: Arc<Server>,
    mut stream: TcpStream,
    address: SocketAddr,
) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    // Otherwise one computer could hold every place there is without ever saying a word. Behind a
    // proxy everybody comes from the same address, and there it is the proxy that waits.
    let knock = match server.config.trust_proxy {
        true => None,
        false => Some(server.knocking.hold(address.ip(), KNOCKS_EACH, Instant::now()).ok_or(ErrorKind::ConnectionRefused)?),
    };
    let (request, rest, posts) = timeout(HANDSHAKE_TIME, read_request(&mut stream)).await??;
    drop(knock);
    if !may_connect(&server.config, &request, address.ip()) {
        // Without a word, so that nobody who tries all addresses there are learns what is here.
        return Ok(());
    }
    // Nothing here belongs in a search engine. There is no robots.txt on purpose: it
    // would keep crawlers from ever seeing this header.
    let respond = async |stream: &mut TcpStream, status: &str, body: &str| {
        // Players wrote some of what is on the page with the reports.
        let kind = if body.starts_with("<!doctype") { "html" } else { "plain" };
        let text = format!(
            "HTTP/1.1 {status}\r\nContent-Type: text/{kind}; charset=utf-8\r\nX-Content-Type-Options: nosniff\r\nContent-Length: {}\r\n\
             Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'\r\n\
             Referrer-Policy: same-origin\r\nCache-Control: no-store\r\nX-Robots-Tag: noindex, nofollow\r\n\
             Connection: close\r\n\r\n{body}",
            body.len()
        );
        timeout(HANDSHAKE_TIME, stream.write_all(text.as_bytes())).await??;
        stream.shutdown().await
    };
    let path = request.uri().path();
    if posts && path != "/reports" {
        return respond(&mut stream, "405 Method Not Allowed", "not here\n").await;
    }
    match path {
        "/health" | "/healthz" => {
            // Whoever asks all the time gets the same answer for a second, and no lock on the rooms.
            let known = server.health.lock().unwrap().clone().filter(|(at, _)| at.elapsed() < Duration::from_secs(1));
            if let Some((_, body)) = known {
                return respond(&mut stream, "200 OK", &body).await;
            }
            let ((rooms, players), bots) = { let all = server.rooms(); (all.count(), all.bots()) };
            let listed = server.config.listed;
            let boards = match &server.boards {
                None => "off",
                Some(b) if b.is_open() => "on",
                Some(_) => "broken",
            };
            let friends = if server.friends.is_open() { "on" } else { "off" };
            let body = format!("ok\nrooms {rooms}\nplayers {players}\nbots {bots}\nlisted {listed}\nboards {boards}\nfriends {friends}\nversion {}\n", env!("CARGO_PKG_VERSION"));
            *server.health.lock().unwrap() = Some((Instant::now(), body.clone()));
            return respond(&mut stream, "200 OK", &body).await;
        }
        "/reports" if let Some(reports) = server.reports.as_ref().filter(|r| !r.password.0.is_empty()) => {
            let from = client_address(&request, address.ip(), server.config.trust_proxy);
            let now = Instant::now();
            let ask = "401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"Reports\", charset=\"UTF-8\"";
            let said = request.headers().get("authorization").and_then(|h| h.to_str().ok());
            let Some(said) = said else { return respond(&mut stream, ask, "This needs a password.\n").await };
            if !server.addresses.may_guess(from, now) {
                return respond(&mut stream, "429 Too Many Requests", "Too many wrong passwords. Wait a few minutes.\n").await;
            }
            if !password_in(said).is_some_and(|p| is_password(&reports.password, &p)) {
                server.addresses.wrong_guess(from, now);
                return respond(&mut stream, ask, "That is not the password.\n").await;
            }
            if posts {
                let length = request.headers().get("content-length").and_then(|h| h.to_str().ok()?.parse::<usize>().ok());
                let Some(length) = length.filter(|l| *l <= MOST_FORM) else {
                    return respond(&mut stream, "413 Content Too Large", "too long\n").await;
                };
                let mut form = rest;
                while form.len() < length {
                    if timeout(HANDSHAKE_TIME, stream.read_buf(&mut form)).await?? == 0 {
                        return Err(ErrorKind::UnexpectedEof.into());
                    }
                }
                form.truncate(length);
                let Some(order) = std::str::from_utf8(&form).ok().and_then(|f| reports.read(f)) else {
                    return respond(&mut stream, "403 Forbidden", "This page is from before the server started again. Open /reports anew.\n").await;
                };
                if let Some(who) = reports.follow(order) {
                    server.rooms().put_out(who, server.now());
                }
                // So that reloading the page doesn't do it again.
                return respond(&mut stream, "303 See Other\r\nLocation: /reports", "").await;
            }
            let here = { let all = server.rooms(); (all.count(), all.bots()) };
            let ((lobbies, players), bots) = here;
            let page = reports.page(&Now { players, lobbies, bots, most: server.config.max_players });
            return respond(&mut stream, "200 OK", &page).await;
        }
        "/play" | "/lobbies" | "/voice" | "/friends" => {}
        "/boards" if server.boards.is_some() => {}
        _ => return respond(&mut stream, "404 Not Found", "not found\n").await,
    }
    let Ok(response) = create_response(&request) else {
        return respond(&mut stream, "426 Upgrade Required", "this is a game server\n").await;
    };
    let from = client_address(&request, address.ip(), server.config.trust_proxy);
    let most = server.config.max_per_address;
    let (counted, most) = match path {
        "/boards" => (&server.readers, DESKS_EACH),
        "/friends" => (&server.guests, GUESTS_EACH),
        _ => (&server.addresses, most),
    };
    let Some(_permit) = counted.admit(from, most, Instant::now()) else {
        return respond(&mut stream, "429 Too Many Requests", "too many connections\n").await;
    };
    let few = match path {
        "/boards" => Some(&server.desks),
        "/friends" => Some(&server.porch),
        _ => None,
    };
    let desk = match few.map(Semaphore::try_acquire) {
        Some(Err(_)) => return respond(&mut stream, "503 Service Unavailable", "try again later\n").await,
        Some(Ok(desk)) => Some(desk),
        None => None,
    };
    let mut bytes = Vec::new();
    write_response(&mut bytes, &response).map_err(Error::other)?;
    timeout(HANDSHAKE_TIME, stream.write_all(&bytes)).await??;

    let largest = match path {
        "/voice" => MAX_VOICE,
        "/boards" => MAX_ASK,
        "/friends" => MAX_WISH,
        _ => MAX_TO_SERVER,
    };
    // A whole round to watch has to fit in, and something small that may wait before it.
    let waiting = if path == "/boards" { MAX_REPLY + 1024 } else { 64 * 1024 };
    let limits = WebSocketConfig::default()
        .read_buffer_size(4096)
        .write_buffer_size(0)
        .max_write_buffer_size(waiting)
        .max_message_size(Some(largest))
        .max_frame_size(Some(largest));
    let socket =
        WebSocketStream::from_partially_read(stream, rest, Role::Server, Some(limits)).await;
    let knock = |password: &protocol::Password| {
        let now = Instant::now();
        let right = server.addresses.may_guess(from, now) && is_password(&server.config.password, password);
        if !right {
            server.addresses.wrong_guess(from, now);
        }
        right
    };
    let knock = (!server.config.password.0.is_empty()).then_some(knock);
    let _ = match path {
        "/lobbies" => browse(&server, socket, from).await,
        "/voice" => voice(&server, socket).await,
        "/boards" => {
            let Some(boards) = &server.boards else { return Ok(()) };
            let know = |code: &str, token: &protocol::Token, id, card| server.rooms().know(code, token, id, card);
            crate::boards::serve(boards, socket, from, know, knock).await
        }
        "/friends" => {
            let house = friends::House {
                friends: &server.friends,
                boards: server.boards.as_ref(),
                rooms: &server.rooms,
                clock: &|| server.now(),
                knock,
            };
            friends::serve(house, socket, from).await
        }
        _ => play(&server, socket, from).await,
    };
    drop(desk);
    Ok(())
}

/// Shows the lobbies to somebody looking for a game, until they hang up. If the whole
/// server has a password, they have to say it first.
async fn browse(server: &Server, socket: Socket, from: IpAddr) -> Result<(), tungstenite::Error> {
    let (mut out, mut incoming) = socket.split();
    let inside = AtomicBool::new(server.config.password.0.is_empty());
    let (tell, mut told) = tokio::sync::mpsc::unbounded_channel();
    let send = async {
        let mut last: Option<(Instant, Arc<Vec<u8>>)> = None;
        loop {
            let list = if inside.load(Relaxed) { server.list() } else { server.outside(Gate::Locked) };
            if last.as_ref().is_none_or(|(at, old)| *old != list || at.elapsed() > LIST_AGAIN) {
                out.send(Message::Binary(list.to_vec().into())).await?;
                last = Some((Instant::now(), list));
            }
            // The answer to a password comes at once.
            if let Ok(Some(gate)) = timeout(LIST_EVERY, told.recv()).await
                && gate != Gate::Open
            {
                out.send(Message::Binary(server.outside(gate).to_vec().into())).await?;
            }
        }
    };
    let receive = async {
        let mut bucket = Bucket::new(2.0, 20.0, Instant::now());
        // Their pings are answered by themselves. Only the password is left to say.
        while let Ok(Some(message)) = timeout(server.config.silence, incoming.next()).await {
            let now = Instant::now();
            if !bucket.take(now) {
                break;
            }
            let password = match message? {
                Message::Ping(_) | Message::Pong(_) => continue,
                Message::Binary(bytes) => protocol::decode_knock(&bytes),
                _ => break,
            };
            let Ok(password) = password else { break };
            let gate = if inside.load(Relaxed) {
                Gate::Open
            } else if !server.addresses.may_guess(from, now) {
                Gate::TooMany
            } else if is_password(&server.config.password, &password) {
                Gate::Open
            } else {
                server.addresses.wrong_guess(from, now);
                Gate::Wrong
            };
            inside.store(gate == Gate::Open, Relaxed);
            let _ = tell.send(gate);
        }
        Ok(())
    };
    tokio::select! {
        r = send => r,
        r = receive => r,
    }
}

/// One player's voice connection, next to that of the game.
async fn voice(server: &Server, mut socket: Socket) -> Result<(), tungstenite::Error> {
    let first = timeout(HANDSHAKE_TIME, socket.next()).await;
    let Ok(Some(Ok(Message::Binary(first)))) = first else { return Ok(()) };
    let Ok(listen) = protocol::decode_listen(&first) else { return Ok(()) };
    let Some((key, ears)) = server.rooms().listen(&listen) else { return Ok(()) };
    let mut messages = Bucket::new(70.0, 150.0, Instant::now());
    // Real time is 50 frames per second. More than that isn't somebody talking.
    let mut frames = Bucket::new(55.0, 60.0, Instant::now());
    let mut flow = Flow::new(Instant::now());
    let mut heard = Instant::now();
    loop {
        if ears.is_closed() || heard.elapsed() > server.config.silence {
            // Whoever reads nothing any more would keep their place here for a quarter of an hour.
            let _ = timeout(Duration::from_secs(1), socket.close(None)).await;
            return Ok(());
        }
        let ready = if flow.is_free() { ears.take(Instant::now()) } else { Vec::new() };
        if let Some(bytes) = flow.next(ready, Instant::now()) {
            match timeout(server.config.silence, socket.send(Message::Binary(bytes.into()))).await {
                Ok(done) => done?,
                Err(_) => return Ok(()),
            }
            continue;
        }
        tokio::select! {
            _ = ears.changed.notified() => {}
            _ = sleep(Duration::from_millis(500)) => {}
            message = socket.next() => {
                heard = Instant::now();
                let bytes = match message {
                    Some(Ok(Message::Binary(bytes))) => bytes,
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                    _ => return Ok(()),
                };
                let Ok(voice) = protocol::decode_voice(&bytes) else { return Ok(()) };
                if !messages.take(heard) {
                    return Ok(());
                }
                flow.heard(&voice);
                // Most only say what has arrived.
                if voice.frames.is_empty() {
                    continue;
                }
                let mut rooms = server.rooms();
                for frame in voice.frames {
                    if frames.take(heard) {
                        rooms.speak(server.now(), &key, frame);
                    }
                }
            }
        }
    }
}

/// Reads up to the end of the headers. Also returns anything after them.
/// What they ask for, what came behind it, and whether it is a form. Only `/reports` takes any.
async fn read_request(stream: &mut TcpStream) -> std::io::Result<(Request, Vec<u8>, bool)> {
    let mut bytes = Vec::with_capacity(1024);
    loop {
        // The blank line may have begun in what was there before.
        let new = bytes.len().saturating_sub(3);
        if stream.read_buf(&mut bytes).await? == 0 || bytes.len() > MAX_REQUEST {
            return Err(ErrorKind::InvalidData.into());
        }
        // Wait for the blank line first, so slow senders don't cost us parsing time.
        if bytes[new..].windows(4).any(|w| w == b"\r\n\r\n") {
            // The library only knows how to read a GET, and the rest of the two is the same.
            let posts = bytes.starts_with(b"POST ");
            if posts {
                bytes.remove(0);
                bytes[..4].copy_from_slice(b"GET ");
            }
            return match Request::try_parse(&bytes) {
                Ok(Some((used, request))) => Ok((request, bytes.split_off(used), posts)),
                _ => Err(ErrorKind::InvalidData.into()),
            };
        }
    }
}

/// Whoever connected to our proxy, if there is one.
fn last_hop(request: &Request) -> Option<IpAddr> {
    let last = request.headers().get_all("x-forwarded-for").iter().next_back()?;
    last.to_str().ok()?.rsplit(',').next()?.trim().parse().ok()
}

/// Whether the settings let them in from there.
fn may_connect(config: &Config, request: &Request, socket: IpAddr) -> bool {
    let from = if config.trust_proxy { last_hop(request) } else { Some(socket) };
    // This computer asks how the server is, and past the proxy so does whatever looks after the container.
    let near = socket.to_canonical().is_loopback() || config.trust_proxy && !request.headers().contains_key("x-forwarded-for");
    config.only_from.is_empty()
        || from.is_some_and(|from| config.only_from.iter().any(|range| range.has(from)))
        || near && matches!(request.uri().path(), "/health" | "/healthz")
}

/// The proxy adds the address it saw at the end, so only the last one counts.
/// Anything before it was sent by the player and can be made up. If that last one
/// is Cloudflare, it is their word for who the player is that counts: players
/// can't come from those addresses themselves.
fn client_address(request: &Request, socket: IpAddr, trust_proxy: bool) -> IpAddr {
    let forwarded = || {
        let last = last_hop(request)?;
        let mut said = request.headers().get_all("cf-connecting-ip").iter();
        match (said.next(), said.next()) {
            (Some(player), None) if is_cloudflare(last) => {
                Some(player.to_str().ok().and_then(|p| p.trim().parse().ok()).unwrap_or(last))
            }
            _ => Some(last),
        }
    };
    if trust_proxy { forwarded().unwrap_or(socket) } else { socket }
}

type Socket = WebSocketStream<TcpStream>;

async fn play(server: &Server, mut socket: Socket, from: IpAddr) -> Result<(), tungstenite::Error> {
    let first = timeout(HANDSHAKE_TIME, socket.next()).await;
    let Ok(Some(Ok(Message::Binary(first)))) = first else { return Ok(()) };
    let hello = match protocol::decode_hello(&first) {
        Ok(hello) => hello,
        Err(protocol::Error::Version(_)) => {
            return hang_up(&mut socket, protocol::version_reply()).await;
        }
        Err(protocol::Error::Malformed) => return Ok(()),
    };
    let outbox = Arc::new(Outbox::default());
    let guessed = !hello.password.0.is_empty();
    let may_guess = server.addresses.may_guess(from, Instant::now());
    let is_back = matches!(hello.enter, Enter::Resume { .. });
    let entered = server.rooms().enter(server.now(), from, hello, may_guess, outbox.clone());
    if let Some(reports) = server.reports.as_ref().filter(|_| !is_back && (entered.is_ok() || entered == Err(Refusal::ServerFull))) {
        let players = server.rooms().count().1;
        reports.counts(players, entered.is_err());
    }
    if matches!(entered, Err(Refusal::WrongPassword)) || (guessed && entered == Err(Refusal::ServerLocked)) {
        server.addresses.wrong_guess(from, Instant::now());
    }
    let key = match entered {
        Ok(key) => key,
        Err(why) => {
            let bytes = protocol::encode_greeting(&Greeting::Refused(why));
            return hang_up(&mut socket, bytes).await;
        }
    };
    // The greeting always comes first, even for someone about to be kicked.
    let result = match outbox.next(Instant::now()) {
        Next::Send(greeting) => {
            let sending = socket.send(Message::Binary(greeting.into()));
            timeout(HANDSHAKE_TIME, sending).await.unwrap_or(Ok(()))
        }
        _ => Ok(()),
    };
    let result = match result {
        Ok(()) => talk(server, socket, &key, &outbox).await,
        failed => failed,
    };
    server.rooms().disconnected(server.now(), &key);
    result
}

/// Sends one last message and gives the player a moment to read it.
async fn hang_up(socket: &mut Socket, bytes: Vec<u8>) -> Result<(), tungstenite::Error> {
    let goodbye = async {
        socket.send(Message::Binary(bytes.into())).await?;
        socket.close(None).await?;
        while let Some(Ok(_)) = socket.next().await {}
        Ok(())
    };
    timeout(Duration::from_secs(2), goodbye).await.unwrap_or(Ok(()))
}

async fn talk(
    server: &Server,
    socket: Socket,
    key: &crate::rooms::Key,
    outbox: &Outbox,
) -> Result<(), tungstenite::Error> {
    let (mut out, mut incoming) = socket.split();

    let send = async {
        loop {
            match outbox.next(Instant::now()) {
                Next::Send(bytes) => out.send(Message::Binary(bytes.into())).await?,
                Next::SendAndClose(bytes) => return Ok(Some(bytes)),
                Next::Wait(None) => outbox.changed().await,
                Next::Wait(Some(time)) => {
                    let _ = timeout(time, outbox.changed()).await;
                }
            }
        }
    };
    let receive = async {
        let mut bucket = Bucket::new(MESSAGE_RATE, MESSAGE_BURST, Instant::now());
        let (mut excess, mut since) = (0, Instant::now());
        loop {
            let Ok(message) = timeout(server.config.silence, incoming.next()).await else {
                return Ok(None);
            };
            let Some(message) = message else { return Ok(None) };
            let message = message?;
            let over = !bucket.take(Instant::now());
            // A burst now and then in a long evening is no attack.
            if over && since.elapsed() > Duration::from_secs(60) {
                excess = 0;
            }
            if over {
                (excess, since) = (excess + 1, Instant::now());
            }
            if excess > MAX_EXCESS {
                return Ok(Some(Refusal::Kicked));
            }
            let decoded = match &message {
                Message::Binary(bytes) => protocol::decode_to_server(bytes),
                Message::Close(_) => return Ok(None),
                Message::Ping(_) | Message::Pong(_) => continue,
                _ => Err(protocol::Error::Malformed),
            };
            let Ok(decoded) = decoded else { return Ok(Some(Refusal::Kicked)) };
            // Positions may be skipped, but never something like a finish.
            if over && matches!(decoded, ToServer::Play(_) | ToServer::Ping(_) | ToServer::Echo(_)) {
                continue;
            }
            let leaving = decoded == ToServer::Leave;
            let result = server.rooms().receive(server.now(), key, decoded);
            if leaving {
                return Ok(None);
            }
            if let Err(why) = result {
                return Ok(Some(why));
            }
        }
    };

    let goodbye: Result<Option<Vec<u8>>, tungstenite::Error> = tokio::select! {
        r = send => r,
        r = receive => r.map(|why| {
            why.map(|why| protocol::encode(&protocol::ToClient::Closed(why)))
        }),
    };
    let mut socket = out.reunite(incoming).expect("both halves are from the same socket");
    match goodbye? {
        Some(bytes) => hang_up(&mut socket, bytes).await,
        None => {
            let _ = timeout(Duration::from_secs(1), socket.close(None)).await;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_those_in_the_settings_get_an_answer() {
        let mut config = Config { trust_proxy: true, only_from: vec![crate::limits::Range::Cloudflare], ..Config::default() };
        let may = |config: &Config, path: &str, forwarded: Option<&str>, socket: &str| {
            let request = tungstenite::http::Request::builder().uri(path);
            let request = forwarded.into_iter().fold(request, |r, f| r.header("X-Forwarded-For", f));
            may_connect(config, &request.body(()).unwrap(), socket.parse().unwrap())
        };
        let proxy = "172.18.0.2";
        assert!(may(&config, "/play", Some("203.0.113.7, 172.70.1.2"), proxy));
        // Straight to the proxy, whatever they claim to be.
        assert!(!may(&config, "/play", Some("172.70.1.2, 203.0.113.7"), proxy) && !may(&config, "/health", Some("203.0.113.7"), proxy));
        // Past the proxy only for how it is.
        assert!(may(&config, "/health", None, proxy) && !may(&config, "/play", None, proxy) && !may(&config, "/reports", None, "127.0.0.1"));
        config.trust_proxy = false;
        assert!(may(&config, "/play", None, "172.70.1.2") && !may(&config, "/play", Some("172.70.1.2"), "203.0.113.7"));
        assert!(may(&config, "/health", None, "127.0.0.1") && !may(&config, "/health", None, "203.0.113.7"));
        config.only_from.clear();
        assert!(may(&config, "/play", None, "203.0.113.7"));
    }

    #[test]
    fn players_behind_cloudflare_are_told_apart_and_nobody_can_pretend() {
        let from = |forwarded: &str, players: &[&str], trust: bool| {
            let mut request = tungstenite::http::Request::builder().header("X-Forwarded-For", forwarded);
            for player in players {
                request = request.header("CF-Connecting-IP", *player);
            }
            let socket: IpAddr = "172.18.0.2".parse().unwrap();
            client_address(&request.body(()).unwrap(), socket, trust).to_string()
        };
        let cloudflare = "172.70.1.2";
        assert_eq!(from(cloudflare, &["203.0.113.7"], true), "203.0.113.7");
        assert_eq!(from(cloudflare, &["2001:db8::7"], true), "2001:db8::7");
        // Whatever the player claims comes before what the proxy saw.
        assert_eq!(from(&format!("1.1.1.1, {cloudflare}"), &["203.0.113.7"], true), "203.0.113.7");
        // Somebody who connects to our proxy directly.
        assert_eq!(from("198.51.100.4", &["203.0.113.7"], true), "198.51.100.4");
        assert_eq!(from(&format!("{cloudflare}, 198.51.100.4"), &["203.0.113.7"], true), "198.51.100.4");
        // Nothing useful from Cloudflare, or no proxy at all.
        assert_eq!(from(cloudflare, &[], true), cloudflare);
        assert_eq!(from(cloudflare, &["who knows"], true), cloudflare);
        assert_eq!(from(cloudflare, &["203.0.113.7", "203.0.113.8"], true), cloudflare);
        assert_eq!(from(cloudflare, &["203.0.113.7"], false), "172.18.0.2");
    }
}
