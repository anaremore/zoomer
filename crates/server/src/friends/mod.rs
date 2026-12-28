//! Friends: who of them is here, their letters and invitations. On connections of their own,
//! and with a lock of their own that no match ever waits for.
//!
//! The server knows nothing of who is whose friend, only what players show it while they
//! are connected. All that it keeps for longer are letters to somebody who isn't here.

mod hub;
mod letters;
#[cfg(test)]
mod tests;

use std::{
    net::IpAddr,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

use futures_util::{SinkExt, StreamExt};
use identity::{
    Purpose,
    friends::{Letter, greeting},
};
use protocol::{At, NoWay, Password, Porch, Spot, Token, Way, Who, Wish, Word, clean_name, decode_wish, encode_porch, encode_word};
use tokio::{net::TcpStream, sync::mpsc::channel, time::timeout};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{Error, Message},
};

use crate::{boards::Boards, limits::Bucket, rooms::Rooms};
use hub::Hub;
pub use letters::{Change, KEPT_FOR, Kept, MOST};

/// To say who they are, and to take each message.
const PATIENCE: Duration = Duration::from_secs(10);
/// Games send a ping much more often than this.
const SILENCE: Duration = Duration::from_secs(60);
/// Words that wait for somebody slow: all friends and all letters fit in.
const WAITING: usize = 400;
/// A clock may be this wrong, in seconds.
const CLOCKS: u64 = 24 * 60 * 60;
const CLEAN_EVERY: Duration = Duration::from_secs(60 * 60);

pub struct Friends {
    hub: Mutex<Hub>,
    /// Ours, as players sign it. Without it there are no friends here, as anybody in between
    /// could pose as a player.
    address: Option<String>,
    cleaned: Mutex<Instant>,
}

/// What a connection needs of the rest of the server.
pub struct House<'a, K> {
    pub friends: &'a Friends,
    pub boards: Option<&'a Boards>,
    /// Never for longer than it takes to look at one room.
    pub rooms: &'a Mutex<Rooms>,
    pub clock: &'a (dyn Fn() -> u64 + Sync),
    /// Whether a password is that of the server, if it has one.
    pub knock: Option<K>,
}

impl<K> House<'_, K> {
    fn rooms(&self) -> MutexGuard<'_, Rooms> {
        self.rooms.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn save(&self, changes: Vec<Change>) {
        if let Some(boards) = self.boards {
            boards.change_letters(changes);
        }
    }
}

impl Friends {
    pub fn new(address: Option<String>) -> Self {
        let now = Instant::now();
        Self { hub: Mutex::new(Hub::new(now)), address, cleaned: Mutex::new(now) }
    }

    pub fn is_open(&self) -> bool {
        self.address.is_some()
    }

    fn hub(&self) -> MutexGuard<'_, Hub> {
        self.hub.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Looks where everyone is. Call about once a second.
    pub fn tick(&self, rooms: &Mutex<Rooms>, boards: Option<&Boards>) {
        let seated = self.hub().seated();
        if !seated.is_empty() {
            // One lock after the other, and never both.
            let spots: Vec<_> = {
                let rooms = rooms.lock().unwrap_or_else(|p| p.into_inner());
                seated.into_iter().map(|(who, code, token)| (who, rooms.spot(&code, &token), code, token)).collect()
            };
            let mut hub = self.hub();
            for (who, spot, code, token) in spots {
                // They may have left, or it is gone.
                let (spot, hosts) = spot.unwrap_or((Spot::Menu, false));
                hub.place(who, &At::Seat { code, token }, spot, hosts);
            }
        }
        if let Some(boards) = boards {
            let old = boards.old_letters();
            if !old.is_empty() {
                self.hub().load(old);
            }
        }
        let mut cleaned = self.cleaned.lock().unwrap_or_else(|p| p.into_inner());
        if cleaned.elapsed() > CLEAN_EVERY {
            *cleaned = Instant::now();
            self.hub().letters.clean(crate::boards::now());
        }
    }
}

type Socket = WebSocketStream<TcpStream>;

async fn send(socket: &mut Socket, bytes: Vec<u8>) -> Result<(), Error> {
    timeout(PATIENCE, socket.send(Message::Binary(bytes.into()))).await.unwrap_or(Err(Error::ConnectionClosed))
}

/// One player's connection to their friends.
pub async fn serve<K: Fn(&Password) -> bool>(house: House<'_, K>, mut socket: Socket, from: IpAddr) -> Result<(), Error> {
    let mut challenge = [0; 32];
    let random = getrandom::fill(&mut challenge).is_ok();
    let address = house.friends.address.as_deref().filter(|_| random);
    let porch = Porch { open: address.is_some(), locked: house.knock.is_some(), challenge };
    send(&mut socket, encode_porch(&porch)).await?;
    let Some(address) = address else { return goodbye(socket).await };
    let Some(who) = meet(&mut socket, &challenge, address, house.knock.as_ref()).await? else { return goodbye(socket).await };
    let banned = house.rooms().banned(&who);
    if let Some(why) = banned {
        send(&mut socket, encode_word(&Word::Banned(why))).await?;
        return goodbye(socket).await;
    }

    let (tell, mut words) = channel(WAITING);
    let visit = house.friends.hub().arrive(who, tell, Instant::now());
    // Whatever ends this, they are gone after it.
    let _here = Here { friends: house.friends, who, visit };
    let mut wishes = Bucket::new(2.0, 40.0, Instant::now());
    let mut heard = Instant::now();
    loop {
        tokio::select! {
            word = words.recv() => {
                let Some(word) = word else { break };
                let last = word == Word::Elsewhere;
                send(&mut socket, encode_word(&word)).await?;
                if last || !house.friends.hub().is_here(who, visit) && words.is_empty() {
                    break;
                }
            }
            message = timeout(SILENCE.saturating_sub(heard.elapsed()), socket.next()) => {
                heard = Instant::now();
                let ok = wishes.take(heard);
                let bytes = match message {
                    Ok(Some(Ok(Message::Binary(bytes)))) if ok => bytes,
                    Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) if ok => continue,
                    _ => break,
                };
                let Ok(wish) = decode_wish(&bytes) else { break };
                if !grant(&house, who, visit, from, wish) {
                    // Why it is over may be waiting: without that they would come right back and put out the other one.
                    while let Ok(word) = words.try_recv() {
                        send(&mut socket, encode_word(&word)).await?;
                    }
                    break;
                }
            }
        }
    }
    goodbye(socket).await
}

/// Gives them a moment to read the last word: whatever they were still saying would tear the connection down before that.
async fn goodbye(mut socket: Socket) -> Result<(), Error> {
    let ends = async {
        let _ = socket.close(None).await;
        while let Some(Ok(_)) = socket.next().await {}
    };
    let _ = timeout(Duration::from_secs(1), ends).await;
    Ok(())
}

struct Here<'a> {
    friends: &'a Friends,
    who: Who,
    visit: u64,
}

impl Drop for Here<'_> {
    fn drop(&mut self) {
        self.friends.hub().leave(self.who, self.visit);
    }
}

/// Who is at the door. They get one try to prove it.
async fn meet(socket: &mut Socket, challenge: &[u8; 32], address: &str, knock: Option<&impl Fn(&Password) -> bool>) -> Result<Option<Who>, Error> {
    let mut inside = knock.is_none();
    // A password, a second one, and the proof.
    for _ in 0..3 {
        let Ok(Some(message)) = timeout(PATIENCE, socket.next()).await else { return Ok(None) };
        let Message::Binary(bytes) = message? else { continue };
        match decode_wish(&bytes) {
            Ok(Wish::Knock(password)) => {
                inside = inside || knock.is_some_and(|knock| knock(&password));
                send(socket, encode_word(&Word::Knocked(inside))).await?;
            }
            Ok(Wish::Meet(proof)) if inside => {
                let id = identity::check(Purpose::Meet, &proof, &greeting(challenge, address)).ok();
                send(socket, encode_word(&Word::Met(id.is_some()))).await?;
                return Ok(id.map(|id| id.code().0));
            }
            _ => return Ok(None),
        }
    }
    Ok(None)
}

/// Does what somebody asks for. False if they break the rules.
fn grant<K>(house: &House<'_, K>, who: Who, visit: u64, from: IpAddr, wish: Wish) -> bool {
    let friends = house.friends;
    if !friends.hub().is_here(who, visit) {
        return false;
    }
    let now = Instant::now();
    match wish {
        Wish::Knock(_) | Wish::Meet(_) => return false,
        Wish::Ties { name, hidden, ties } => friends.hub().ties(who, name, hidden, ties),
        Wish::At(at) => {
            let found = match &at {
                At::Seat { code, token } => {
                    let mut rooms = house.rooms();
                    rooms.recognize(code, token, who, (house.clock)());
                    rooms.spot(code, token)
                }
                _ => None,
            };
            let (spot, hosts) = found.unwrap_or((Spot::Menu, false));
            let mut hub = friends.hub();
            hub.at(who, at.clone());
            if let At::Seat { .. } = at {
                hub.place(who, &at, spot, hosts);
            }
        }
        Wish::Post(signed) => {
            let Some(letter) = open(who, signed) else { return false };
            // Whoever has a wrong clock hears no more than that.
            let (taken, changes) = match letter {
                Some(letter) => friends.hub().post(letter, from, now),
                None => (false, Vec::new()),
            };
            house.save(changes);
            friends.hub().tell(who, Word::Posted(taken));
        }
        Wish::Had { from, number } => {
            let changes = friends.hub().letters.drop_from(from, who, Some(number));
            house.save(changes);
        }
        Wish::TakeBack(reader) => {
            let changes = friends.hub().letters.drop_from(who, reader, None);
            house.save(changes);
        }
        Wish::Invite(tie) => friends.hub().invite(who, tie, now),
        Wish::Accept(number) => {
            let way = accept(house, who, number, now);
            friends.hub().tell(who, Word::Go { number, way });
        }
    }
    true
}

fn accept<K>(house: &House<'_, K>, who: Who, number: u32, now: Instant) -> Result<Way, NoWay> {
    let open = house.friends.hub().invitation(number, who, now).ok_or(NoWay::Over)?;
    let seat: Token = open.seat;
    let way = house.rooms().way(&open.code, &seat, who, (house.clock)());
    // A full lobby may have a place later.
    if way != Err(NoWay::Full) {
        house.friends.hub().used(number);
    }
    way
}

/// A letter that this player really wrote to somebody else. Nothing inside if it says that
/// it is from another day.
fn open(writer: Who, signed: Vec<u8>) -> Option<Option<Kept>> {
    let (id, letter) = Letter::open(&signed).ok()?;
    let now = crate::boards::now();
    let fine = id.code().0 == writer && letter.to.0 != writer && clean_name(&letter.name) == letter.name;
    let kept = Kept { writer, reader: letter.to.0, number: letter.number, signed, at: now };
    fine.then(|| Some(kept).filter(|_| letter.at.abs_diff(now) <= CLOCKS))
}
