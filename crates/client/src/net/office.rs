//! Talks to the leaderboards of a server, on its own thread and connection, so that neither
//! the game nor a match ever waits for it. It connects when there is something to ask, and
//! hangs up again soon after.

use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use futures_util::{SinkExt, StreamExt};
use identity::{
    Identity, Purpose,
    boards::{Card, Week, entry},
};
use protocol::{Ask, Desk, Listing, MAX_REPLY, Password, Query, Reply, Token, Verdict, Who, decode_desk, decode_reply, encode_ask};
use sim::Recording;
use tokio::{
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    time::{sleep, timeout},
};
use tokio_tungstenite::tungstenite::Message;

use super::link::{End, Socket, dial, known_as};

/// A connection where nothing happens is given back.
const IDLE: Duration = Duration::from_secs(12);
/// For the answer to a question.
const PATIENCE: Duration = Duration::from_secs(12);
/// For our turn with a round. If it takes longer, we hand it in again another time.
const TURN: Duration = Duration::from_secs(5 * 60);
/// Tells the server that we are still waiting.
const NUDGE: Duration = Duration::from_secs(15);

pub enum Job {
    Week,
    /// With the friends whose rounds are wanted, if it is about those.
    Board(Query, Vec<Who>),
    Watch(u64),
    /// How the player wants to be shown.
    Card(Card),
    /// A signed round, and what we call it.
    HandIn { name: String, round: Vec<u8>, card: Card },
    /// That it is us in this seat.
    Prove { code: String, token: Token, card: Card },
}

pub enum News {
    Desk(Desk),
    /// The signed layout of the week, and what it says.
    Week(Vec<u8>, Week),
    Board(Listing),
    /// None if it isn't kept any more, or not something that this game can play.
    Round(Option<Recording>),
    HandedIn(String, Verdict),
    Card(bool),
    Proven(bool),
    /// The server has no time for the question.
    Busy,
    /// Nothing came of anything that was asked, and why, in plain words.
    Failed(String),
}

pub struct Office {
    jobs: UnboundedSender<Job>,
    news: Mutex<Receiver<News>>,
}

impl Office {
    /// Until this is dropped. The password is that of the whole server, if it has one.
    pub fn open(server: &str, player: Option<Arc<Identity>>, password: Option<Password>) -> Self {
        let (jobs, inbox) = unbounded_channel();
        let (tell, news) = channel();
        let mut clerk = Clerk { server: server.to_owned(), player, password, inbox, tell, todo: VecDeque::new() };
        let work = move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
            if let Ok(runtime) = runtime {
                runtime.block_on(clerk.work());
            }
        };
        if let Err(e) = std::thread::Builder::new().name("leaderboards".into()).spawn(work) {
            eprintln!("No leaderboards: {e}");
        }
        Self { jobs, news: Mutex::new(news) }
    }

    pub fn ask(&self, job: Job) {
        let _ = self.jobs.send(job);
    }

    pub fn news(&self) -> Vec<News> {
        self.news.lock().unwrap().try_iter().collect()
    }
}

struct Clerk {
    server: String,
    player: Option<Arc<Identity>>,
    password: Option<Password>,
    inbox: UnboundedReceiver<Job>,
    tell: Sender<News>,
    todo: VecDeque<Job>,
}

/// The game is over, or has another server now.
struct Gone;

impl Clerk {
    async fn work(&mut self) {
        while let Some(job) = self.inbox.recv().await {
            self.todo.push_back(job);
            while !self.todo.is_empty() {
                match self.visit().await {
                    Ok(Ok(())) => {}
                    Ok(Err(Gone)) => return,
                    Err(why) => {
                        // Whoever asked decides when to try again.
                        self.todo.clear();
                        while let Ok(job) = self.inbox.try_recv() {
                            drop(job);
                        }
                        if self.tell.send(News::Failed(why)).is_err() {
                            return;
                        }
                    }
                }
            }
        }
    }

    fn say(&self, news: News) {
        let _ = self.tell.send(news);
    }

    /// One connection, until there is nothing more to ask.
    async fn visit(&mut self) -> Result<Result<(), Gone>, String> {
        let lost = || String::from("The connection to the leaderboards was lost.");
        let mut socket = dial(&self.server, "boards", MAX_REPLY).await.map_err(|end| match end {
            // Older servers have no such door.
            End::Final(_) => "This server has no leaderboards.".into(),
            End::Lost(why) => why,
            End::Left | End::Refused(_) => lost(),
        })?;
        let first = timeout(PATIENCE, hear(&mut socket)).await.ok().flatten().ok_or_else(lost)?;
        let desk = decode_desk(&first).map_err(|e| e.text().to_owned())?;
        self.say(News::Desk(desk));
        if !desk.open {
            return Err("The leaderboards of this server are closed right now.".into());
        }
        if desk.locked {
            let password = self.password.clone().ok_or("This server needs its password first. Look into Multiplayer.")?;
            send(&mut socket, &Ask::Knock(password)).await.ok_or_else(lost)?;
            let answer = timeout(PATIENCE, hear(&mut socket)).await.ok().flatten().ok_or_else(lost)?;
            if decode_reply(&answer) != Ok(Reply::Knocked(true)) {
                return Err("The password of this server is another one now.".into());
            }
        }
        // A challenge is only good for one answer.
        let mut challenge = Some(desk.challenge);
        // A round that waits for its turn, and since when. Other questions go on meanwhile.
        let mut handed: Option<(String, Instant)> = None;
        let mut asked: Option<Instant> = None;
        let mut quiet = Instant::now();
        let mut nudged = Instant::now();
        loop {
            while asked.is_none() {
                // Another seat takes another connection, which has to wait until the round has its verdict.
                let next = self.todo.iter().position(|j| match j {
                    Job::HandIn { .. } => handed.is_none(),
                    Job::Prove { .. } => handed.is_none() || challenge.is_some(),
                    _ => true,
                });
                let Some(job) = next.and_then(|at| self.todo.remove(at)) else { break };
                if matches!(job, Job::Prove { .. }) && challenge.is_none() {
                    self.todo.push_front(job);
                    return Ok(Ok(()));
                }
                let name = if let Job::HandIn { name, .. } = &job { Some(name.clone()) } else { None };
                // Nobody to sign, or no way to say where.
                let Some(ask) = self.put(job, &mut challenge) else { continue };
                send(&mut socket, &ask).await.ok_or_else(lost)?;
                quiet = Instant::now();
                match name {
                    Some(name) => handed = Some((name, quiet)),
                    None => asked = Some(quiet),
                }
            }
            let busy = asked.is_some() || handed.is_some();
            tokio::select! {
                bytes = hear(&mut socket) => {
                    let reply = bytes.and_then(|b| decode_reply(&b).ok()).ok_or_else(lost)?;
                    quiet = Instant::now();
                    if let Reply::HandedIn(verdict) = reply {
                        let waits = matches!(verdict, Verdict::Waiting(_));
                        if let Some((name, _)) = &handed {
                            self.say(News::HandedIn(name.clone(), verdict));
                        }
                        if !waits {
                            handed = None;
                        }
                        continue;
                    }
                    asked = None;
                    self.say(match reply {
                        Reply::Week(note) => match Week::open(&note) {
                            Ok((_, week)) => News::Week(note, week),
                            Err(_) => News::Busy,
                        },
                        Reply::Board(listing) => News::Board(listing),
                        Reply::Round(_, round) => News::Round(round.and_then(|r| Recording::decode(&r).ok())),
                        Reply::Card(taken) => News::Card(taken),
                        Reply::Proven(yes) => News::Proven(yes),
                        Reply::Later => News::Busy,
                        Reply::Knocked(_) | Reply::HandedIn(_) => continue,
                    });
                }
                job = self.inbox.recv() => match job {
                    Some(job) => self.todo.push_back(job),
                    None => {
                        let _ = timeout(Duration::from_secs(1), socket.close(None)).await;
                        return Ok(Err(Gone));
                    }
                },
                () = sleep(Duration::from_secs(1)) => {
                    let late = asked.is_some_and(|at| at.elapsed() > PATIENCE);
                    if late || handed.as_ref().is_some_and(|h| h.1.elapsed() > TURN) {
                        return Err(lost());
                    }
                    if !busy && quiet.elapsed() > IDLE {
                        let _ = timeout(Duration::from_secs(1), socket.close(None)).await;
                        return Ok(Ok(()));
                    }
                    if busy && nudged.elapsed() > NUDGE {
                        nudged = Instant::now();
                        socket.send(Message::Ping(Vec::new().into())).await.map_err(|_| lost())?;
                    }
                }
            }
        }
    }

    /// Signs whatever has to be signed. The key stays here.
    fn put(&self, job: Job, challenge: &mut Option<[u8; 32]>) -> Option<Ask> {
        let player = self.player.as_ref();
        let sign = |card: Card| card.sign(player?).ok();
        Some(match job {
            Job::Week => Ask::Week,
            Job::Board(query, friends) => Ask::Board(query, friends),
            Job::Watch(number) => Ask::Watch(number),
            Job::Card(card) => Ask::Card(sign(card)?),
            Job::HandIn { round, card, .. } => Ask::HandIn { round, card: sign(card)? },
            Job::Prove { code, token, card } => {
                let said = entry(&challenge.take()?, &token, &known_as(&self.server)?);
                Ask::Prove { code, token, proof: player?.sign(Purpose::Enter, &said).ok()?, card: sign(card)? }
            }
        })
    }
}

async fn send(socket: &mut Socket, ask: &Ask) -> Option<()> {
    // A large round over a slow line takes a while.
    let message = Message::Binary(encode_ask(ask).into());
    timeout(Duration::from_secs(30), socket.send(message)).await.ok()?.ok()
}

/// The next message with something in it.
async fn hear(socket: &mut Socket) -> Option<Vec<u8>> {
    loop {
        match socket.next().await? {
            Ok(Message::Binary(bytes)) => return Some(bytes.to_vec()),
            Ok(Message::Ping(_) | Message::Pong(_)) => {}
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use identity::boards::Shown;
    use protocol::{decode_ask, encode_desk, encode_reply};

    /// Two rooms one after the other, while the judge still has a round.
    #[test]
    fn a_second_seat_waits_for_the_verdict() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let server = format!("ws://{}/play", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            runtime.block_on(async {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                loop {
                    let mut socket = tokio_tungstenite::accept_async(listener.accept().await.unwrap().0).await.unwrap();
                    let desk = Desk { open: true, matches: true, locked: false, challenge: [1; 32], week: 1 };
                    let _ = socket.send(Message::Binary(encode_desk(&desk).into())).await;
                    let mut judging = false;
                    loop {
                        let reply = match timeout(Duration::from_millis(500), socket.next()).await {
                            Err(_) if std::mem::take(&mut judging) => Reply::HandedIn(Verdict::Counts { best: true, week: None, always: None }),
                            Err(_) => continue,
                            Ok(Some(Ok(Message::Binary(ask)))) => match decode_ask(&ask).unwrap() {
                                Ask::Prove { .. } => Reply::Proven(true),
                                _ => {
                                    judging = true;
                                    Reply::HandedIn(Verdict::Waiting(0))
                                }
                            },
                            _ => break,
                        };
                        let _ = socket.send(Message::Binary(encode_reply(&reply).into())).await;
                    }
                }
            });
        });
        let office = Office::open(&server, Some(Arc::new(Identity::new().unwrap())), None);
        let card = Card { at: 1, shown: Shown::Name, name: "Robin".into() };
        office.ask(Job::HandIn { name: "a".into(), round: vec![1; 100], card: card.clone() });
        for seat in 0..2 {
            office.ask(Job::Prove { code: "ACDEF".into(), token: [seat; 16], card: card.clone() });
        }
        let (mut heard, end) = (String::new(), Instant::now() + Duration::from_secs(15));
        while heard.matches('p').count() < 2 && Instant::now() < end {
            for news in office.news() {
                heard += match news {
                    News::HandedIn(_, Verdict::Waiting(_)) => "w",
                    News::HandedIn(..) => "v",
                    News::Proven(true) => "p",
                    News::Desk(_) => "",
                    _ => "?",
                };
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(heard, "wpvp");
    }
}
