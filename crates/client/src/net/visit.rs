//! The connection to friends, on its own thread, so that neither the game nor a match ever
//! waits for it. It stays for as long as there is somebody to hear of, and comes back by
//! itself when it is lost.

use std::{
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use futures_util::{SinkExt, StreamExt};
use identity::{
    Identity, Purpose,
    friends::{Code, Letter, greeting},
};
use protocol::{MAX_WORD, Password, Wish, Word, decode_porch, decode_word, encode_wish};
use tokio::{
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    time::{sleep, timeout},
};
use tokio_tungstenite::tungstenite::Message;

use super::link::{End, Socket, dial, known_as};

/// For the answer to who we are.
const PATIENCE: Duration = Duration::from_secs(12);
/// Keeps proxies from cutting the line, and tells both sides that the other is there.
const PING_EVERY: Duration = Duration::from_secs(20);
const SILENCE: Duration = Duration::from_secs(50);
/// Between tries, longer every time.
const PAUSES: [u64; 6] = [2, 5, 10, 20, 40, 60];

pub enum Errand {
    Wish(Wish),
    /// To be signed first.
    Write(Letter),
}

pub enum Tidings {
    /// We are in, and the server knows nothing of us yet.
    In,
    Word(Word),
    /// By whom, and what. The signature is fine.
    Letter(Code, Letter),
    /// Out of reach right now, and why, in plain words.
    Lost(String),
    /// It won't work here, and why. Nothing more comes after this.
    Closed(String),
}

pub struct Visit {
    errands: UnboundedSender<Errand>,
    tidings: Mutex<Receiver<Tidings>>,
}

impl Visit {
    /// Until this is dropped. The password is that of the whole server, if we know it.
    pub fn open(server: &str, player: Arc<Identity>, password: Option<Password>) -> Self {
        let (errands, inbox) = unbounded_channel();
        let (tell, tidings) = channel();
        let mut guest = Guest { server: server.to_owned(), player, password, inbox, tell };
        let work = move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
            if let Ok(runtime) = runtime {
                runtime.block_on(guest.stay());
            }
        };
        if let Err(e) = std::thread::Builder::new().name("friends".into()).spawn(work) {
            eprintln!("No friends: {e}");
        }
        Self { errands, tidings: Mutex::new(tidings) }
    }

    pub fn send(&self, errand: Errand) {
        let _ = self.errands.send(errand);
    }

    pub fn tidings(&self) -> Vec<Tidings> {
        self.tidings.lock().unwrap().try_iter().collect()
    }
}

struct Guest {
    server: String,
    player: Arc<Identity>,
    password: Option<Password>,
    inbox: UnboundedReceiver<Errand>,
    tell: Sender<Tidings>,
}

fn lost() -> End {
    End::Lost("The connection to your friends was lost.".into())
}

async fn send(socket: &mut Socket, wish: &Wish) -> Result<(), End> {
    let message = Message::Binary(encode_wish(wish).into());
    match timeout(PATIENCE, socket.send(message)).await {
        Ok(Ok(())) => Ok(()),
        _ => Err(lost()),
    }
}

/// The next message with something in it.
async fn hear(socket: &mut Socket) -> Result<Vec<u8>, End> {
    let next = async {
        loop {
            match socket.next().await {
                Some(Ok(Message::Binary(bytes))) => return Ok(bytes.to_vec()),
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                _ => return Err(lost()),
            }
        }
    };
    timeout(PATIENCE, next).await.unwrap_or_else(|_| Err(lost()))
}

impl Guest {
    async fn stay(&mut self) {
        let mut tries = 0;
        loop {
            let since = Instant::now();
            let why = match self.visit().await {
                End::Left => return,
                End::Final(why) => {
                    let _ = self.tell.send(Tidings::Closed(why));
                    return;
                }
                End::Lost(why) => why,
                End::Refused(_) => String::new(),
            };
            if self.tell.send(Tidings::Lost(why)).is_err() {
                return;
            }
            if since.elapsed() > SILENCE {
                tries = 0;
            }
            // Not everyone at once when a server comes back.
            let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            let spread = clock.map_or(0, |d| u64::from(d.subsec_micros() ^ std::process::id())) % 1500;
            let pause = Duration::from_millis(PAUSES[tries.min(PAUSES.len() - 1)] * 1000 + spread);
            tries += 1;
            tokio::select! {
                () = sleep(pause) => {}
                left = async { while self.inbox.recv().await.is_some() {} } => return left,
            }
        }
    }

    /// One connection, until something goes wrong.
    async fn visit(&mut self) -> End {
        match self.enter().await {
            Ok(mut socket) => {
                let end = self.follow(&mut socket).await;
                let _ = timeout(Duration::from_secs(1), socket.close(None)).await;
                end
            }
            Err(end) => end,
        }
    }

    async fn enter(&mut self) -> Result<Socket, End> {
        let mut socket = dial(&self.server, "friends", MAX_WORD).await.map_err(|end| match end {
            // Older servers have no such door.
            End::Final(_) => End::Final("Friends can't meet on this server.".into()),
            end => end,
        })?;
        let porch = decode_porch(&hear(&mut socket).await?).map_err(|e| match e {
            // Whichever of the two is older gets its update soon.
            protocol::Error::Version(_) => End::Lost(e.text().into()),
            e => End::Final(e.text().into()),
        })?;
        if !porch.open {
            return Err(End::Final("Friends can't meet on this server.".into()));
        }
        if porch.locked {
            let ask = "This server needs its password first. Look into Multiplayer.";
            let password = self.password.clone().ok_or(End::Final(ask.into()))?;
            send(&mut socket, &Wish::Knock(password)).await?;
            if decode_word(&hear(&mut socket).await?) != Ok(Word::Knocked(true)) {
                return Err(End::Final("The password of this server is another one now.".into()));
            }
        }
        let address = known_as(&self.server).ok_or_else(lost)?;
        let proof = self.player.sign(Purpose::Meet, &greeting(&porch.challenge, &address));
        let proof = proof.map_err(|_| End::Final("Your key can't sign.".into()))?;
        send(&mut socket, &Wish::Meet(proof)).await?;
        match decode_word(&hear(&mut socket).await?) {
            Ok(Word::Met(true)) => Ok(socket),
            Ok(Word::Met(false)) => Err(End::Final("This server goes by another address, so it can't tell who you are.".into())),
            _ => Err(lost()),
        }
    }

    async fn follow(&mut self, socket: &mut Socket) -> End {
        // Whoever gets `In` starts from the beginning.
        while self.inbox.try_recv().is_ok() {}
        if self.tell.send(Tidings::In).is_err() {
            return End::Left;
        }
        let (mut heard, mut next_ping) = (Instant::now(), Instant::now() + PING_EVERY);
        loop {
            tokio::select! {
                message = socket.next() => {
                    heard = Instant::now();
                    let bytes = match message {
                        Some(Ok(Message::Binary(bytes))) => bytes,
                        Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                        _ => return lost(),
                    };
                    let tidings = match decode_word(&bytes) {
                        Ok(Word::Banned(why)) => {
                            let _ = self.tell.send(Tidings::Word(Word::Banned(why)));
                            return End::Final(why.says());
                        }
                        Ok(Word::Elsewhere) => return End::Final("You are playing with another copy of the game. Your friends see that one.".into()),
                        Ok(Word::Letter(signed)) => match Letter::open(&signed) {
                            Ok((from, letter)) if letter.to == self.player.id().code() => Tidings::Letter(from.code(), letter),
                            _ => continue,
                        },
                        Ok(word) => Tidings::Word(word),
                        Err(_) => return lost(),
                    };
                    if self.tell.send(tidings).is_err() {
                        return End::Left;
                    }
                }
                errand = self.inbox.recv() => {
                    let wish = match errand {
                        Some(Errand::Wish(wish)) => wish,
                        Some(Errand::Write(letter)) => match letter.sign(&self.player) {
                            Ok(signed) => Wish::Post(signed),
                            Err(_) => continue,
                        },
                        None => return End::Left,
                    };
                    if let Err(end) = send(socket, &wish).await {
                        return end;
                    }
                }
                () = sleep(next_ping.saturating_duration_since(Instant::now())) => {
                    next_ping = Instant::now() + PING_EVERY;
                    if heard.elapsed() > SILENCE || socket.send(Message::Ping(Vec::new().into())).await.is_err() {
                        return lost();
                    }
                }
            }
        }
    }
}
