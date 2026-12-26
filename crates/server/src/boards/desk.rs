//! One connection to the leaderboards. It can only ask one thing at a time, and never has
//! anything to do with the connection that a match runs over.

use std::{
    net::IpAddr,
    time::{Duration, Instant},
};

use futures_util::{SinkExt, StreamExt};
use identity::{
    Id,
    boards::{Card, entry, week_of},
};
use protocol::{Ask, Desk, Password, Reply, Token, decode_ask, encode_desk, encode_reply};
use tokio::{
    net::TcpStream,
    sync::{mpsc::unbounded_channel, oneshot},
    time::timeout,
};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{Error, Message},
};

use super::{Boards, Job};
use crate::limits::Bucket;

/// Whoever says nothing for this long has to connect again. A large round over a slow line
/// has to be here in this time too.
const SILENCE: Duration = Duration::from_secs(45);
/// For a page of a leaderboard, or taking part of an answer.
const PATIENCE: Duration = Duration::from_secs(10);
/// However busy it is, no connection stays longer.
const LONGEST: Duration = Duration::from_secs(10 * 60);

/// `know` is told who sits in a seat, once they have proven it. `knock` says whether a
/// password is that of the server, if it has one.
pub async fn serve(
    boards: &Boards,
    mut socket: WebSocketStream<TcpStream>,
    from: IpAddr,
    know: impl Fn(&str, &Token, Id, Card) -> bool,
    knock: Option<impl Fn(&Password) -> bool>,
) -> Result<(), Error> {
    let mut challenge = [0; 32];
    let random = getrandom::fill(&mut challenge).is_ok();
    let address = boards.address.as_deref().filter(|_| random);
    let desk = Desk { open: boards.is_open(), matches: address.is_some(), locked: knock.is_some(), challenge, week: week_of(super::now()) };
    let send = async |socket: &mut WebSocketStream<TcpStream>, bytes: Vec<u8>| {
        timeout(PATIENCE, socket.send(Message::Binary(bytes.into()))).await.unwrap_or(Err(Error::ConnectionClosed))
    };
    send(&mut socket, encode_desk(&desk)).await?;
    let mut challenge = Some(challenge);
    let mut inside = knock.is_none();
    let mut asks = Bucket::new(2.0, 20.0, Instant::now());
    let (tell, mut verdicts) = unbounded_channel();
    let (began, mut heard) = (Instant::now(), Instant::now());
    while began.elapsed() < LONGEST {
        let bytes = tokio::select! {
            Some(verdict) = verdicts.recv() => {
                send(&mut socket, encode_reply(&Reply::HandedIn(verdict))).await?;
                heard = Instant::now();
                continue;
            }
            message = timeout(SILENCE.saturating_sub(heard.elapsed()), socket.next()) => match message {
                Ok(Some(Ok(Message::Binary(bytes)))) => bytes,
                Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) if asks.take(Instant::now()) => {
                    // Whoever waits for the judge has nothing else to say.
                    heard = Instant::now();
                    continue;
                }
                _ => break,
            }
        };
        heard = Instant::now();
        // Games wait for their answers, so nobody gets here by accident.
        if !asks.take(heard) {
            break;
        }
        let Ok(ask) = decode_ask(&bytes) else { break };
        drop(bytes);
        let (answer, answered) = oneshot::channel();
        let asked = match ask {
            Ask::Knock(password) => {
                inside = inside || knock.as_ref().is_some_and(|knock| knock(&password));
                answer.send(Reply::Knocked(inside)).is_ok()
            }
            _ if !inside => break,
            Ask::Week => boards.ask(Job::Week(answer)),
            Ask::Board(query, friends) => boards.ask(Job::Board(query, friends, answer)),
            Ask::Watch(number) => boards.ask(Job::Watch(number, answer)),
            Ask::Card(card) => boards.ask(Job::Card(card, answer)),
            Ask::HandIn { round, card } => {
                if !boards.ask(Job::HandIn { from, round, card, tell: tell.clone() }) {
                    let _ = tell.send(protocol::Verdict::Later);
                }
                continue;
            }
            Ask::Prove { code, token, proof, card } => {
                let (tell, told) = oneshot::channel();
                let proven = if let (Some(address), Some(challenge)) = (address, challenge.take()) {
                    boards.ask(Job::Prove { said: entry(&challenge, &token, address), proof, card, tell });
                    // Too busy to look at it. A game takes a no for the whole evening, but asks again after a lost connection.
                    let Ok(Ok(who)) = timeout(PATIENCE, told).await else { break };
                    who.is_some_and(|(id, card)| know(&code, &token, id, card))
                } else {
                    false
                };
                drop(answer.send(Reply::Proven(proven)));
                true
            }
        };
        let reply = if asked { timeout(PATIENCE, answered).await.ok().and_then(Result::ok) } else { None };
        send(&mut socket, encode_reply(&reply.unwrap_or(Reply::Later))).await?;
    }
    let _ = timeout(Duration::from_secs(1), socket.close(None)).await;
    Ok(())
}
