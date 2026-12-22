//! Sockets: the health check, the WebSocket handshake and each player's connection.

use std::{
    io::{Error, ErrorKind},
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use futures_util::{SinkExt, StreamExt};
use protocol::{Greeting, MAX_TO_SERVER, Refusal, ToServer};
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
    Config,
    limits::{Addresses, Bucket},
    outbox::{Next, Outbox},
    rooms::Rooms,
};

const MAX_REQUEST: usize = 8 * 1024;
const HANDSHAKE_TIME: Duration = Duration::from_secs(5);
/// Messages per second, and how many may arrive at once after a hiccup.
const MESSAGE_RATE: f64 = 250.0;
const MESSAGE_BURST: f64 = 600.0;
/// Messages over the limit before the connection is closed.
const MAX_EXCESS: u32 = 500;

/// How often the server moves the traffic of its matches along.
const TRAFFIC_EVERY: Duration = Duration::from_millis(16);

struct Server {
    config: Config,
    rooms: Mutex<Rooms>,
    addresses: Arc<Addresses>,
    began: Instant,
}

impl Server {
    /// Microseconds since the server started. This is the clock players follow.
    fn now(&self) -> u64 {
        self.began.elapsed().as_micros() as u64
    }

    fn rooms(&self) -> std::sync::MutexGuard<'_, Rooms> {
        // A bug in one room must not take the others down with it.
        self.rooms.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Serves until `shutdown` completes, then says goodbye to everyone.
pub async fn run(
    listener: TcpListener,
    config: Config,
    shutdown: impl Future<Output = ()>,
) -> std::io::Result<()> {
    let slots = Arc::new(Semaphore::new(config.max_connections));
    let server = Arc::new(Server {
        rooms: Mutex::new(Rooms::new(config.clone())),
        config,
        addresses: Arc::default(),
        began: Instant::now(),
    });
    let mut tasks = JoinSet::new();
    let mut clock = tokio::time::interval(TRAFFIC_EVERY);
    clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    tokio::pin!(shutdown);
    loop {
        tokio::select! {
            _ = &mut shutdown => break,
            _ = clock.tick() => {
                let now = server.now();
                server.rooms().tick(now);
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
    server.rooms().close_all();
    let everyone = async { while tasks.join_next().await.is_some() {} };
    let _ = timeout(Duration::from_secs(3), everyone).await;
    Ok(())
}

async fn serve(
    server: Arc<Server>,
    mut stream: TcpStream,
    address: SocketAddr,
) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    let (request, rest) = timeout(HANDSHAKE_TIME, read_request(&mut stream)).await??;
    // Nothing here belongs in a search engine. There is no robots.txt on purpose: it
    // would keep crawlers from ever seeing this header.
    let respond = async |stream: &mut TcpStream, status: &str, body: &str| {
        let text = format!(
            "HTTP/1.1 {status}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\
             Cache-Control: no-store\r\nX-Robots-Tag: noindex, nofollow\r\n\
             Connection: close\r\n\r\n{body}",
            body.len()
        );
        timeout(HANDSHAKE_TIME, stream.write_all(text.as_bytes())).await??;
        stream.shutdown().await
    };
    match request.uri().path() {
        "/health" | "/healthz" => {
            let (rooms, players) = server.rooms().count();
            let body = format!("ok\nrooms {rooms}\nplayers {players}\n");
            return respond(&mut stream, "200 OK", &body).await;
        }
        "/play" => {}
        _ => return respond(&mut stream, "404 Not Found", "not found\n").await,
    }
    let Ok(response) = create_response(&request) else {
        return respond(&mut stream, "426 Upgrade Required", "this is a game server\n").await;
    };
    let from = client_address(&request, address.ip(), server.config.trust_proxy);
    let most = server.config.max_per_address;
    let Some(_permit) = server.addresses.admit(from, most, Instant::now()) else {
        return respond(&mut stream, "429 Too Many Requests", "too many connections\n").await;
    };
    let mut bytes = Vec::new();
    write_response(&mut bytes, &response).map_err(Error::other)?;
    timeout(HANDSHAKE_TIME, stream.write_all(&bytes)).await??;

    let limits = WebSocketConfig::default()
        .read_buffer_size(4096)
        .write_buffer_size(0)
        .max_write_buffer_size(64 * 1024)
        .max_message_size(Some(MAX_TO_SERVER))
        .max_frame_size(Some(MAX_TO_SERVER));
    let socket =
        WebSocketStream::from_partially_read(stream, rest, Role::Server, Some(limits)).await;
    let _ = play(&server, socket).await;
    Ok(())
}

/// Reads up to the end of the headers. Also returns anything after them.
async fn read_request(stream: &mut TcpStream) -> std::io::Result<(Request, Vec<u8>)> {
    let mut bytes = Vec::with_capacity(1024);
    loop {
        if stream.read_buf(&mut bytes).await? == 0 || bytes.len() > MAX_REQUEST {
            return Err(ErrorKind::InvalidData.into());
        }
        // Wait for the blank line first, so slow senders don't cost us parsing time.
        if bytes.windows(4).any(|w| w == b"\r\n\r\n") {
            return match Request::try_parse(&bytes) {
                Ok(Some((used, request))) => Ok((request, bytes.split_off(used))),
                _ => Err(ErrorKind::InvalidData.into()),
            };
        }
    }
}

/// The proxy adds the address it saw at the end, so only the last one counts.
/// Anything before it was sent by the player and can be made up.
fn client_address(request: &Request, socket: IpAddr, trust_proxy: bool) -> IpAddr {
    let forwarded = || {
        let last = request.headers().get_all("x-forwarded-for").iter().next_back()?;
        last.to_str().ok()?.rsplit(',').next()?.trim().parse().ok()
    };
    if trust_proxy { forwarded().unwrap_or(socket) } else { socket }
}

type Socket = WebSocketStream<TcpStream>;

async fn play(server: &Server, mut socket: Socket) -> Result<(), tungstenite::Error> {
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
    let entered = server.rooms().enter(server.now(), hello, outbox.clone());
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
        let mut excess = 0;
        loop {
            let Ok(message) = timeout(server.config.silence, incoming.next()).await else {
                return Ok(None);
            };
            let Some(message) = message else { return Ok(None) };
            let message = message?;
            let over = !bucket.take(Instant::now());
            excess += u32::from(over);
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
            if over && matches!(decoded, ToServer::Play(_) | ToServer::Ping(_)) {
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
    fn forwarded_addresses_need_a_trusted_proxy() {
        let request = tungstenite::http::Request::builder()
            .header("X-Forwarded-For", "10.9.9.9")
            .header("X-Forwarded-For", "1.2.3.4, 203.0.113.7")
            .body(())
            .unwrap();
        let socket: IpAddr = "172.18.0.2".parse().unwrap();
        assert_eq!(client_address(&request, socket, false), socket);
        assert_eq!(client_address(&request, socket, true).to_string(), "203.0.113.7");
        let bare = tungstenite::http::Request::builder().body(()).unwrap();
        assert_eq!(client_address(&bare, socket, true), socket);
    }
}
