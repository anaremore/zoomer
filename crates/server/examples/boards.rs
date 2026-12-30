//! Tries the leaderboards of a server on this PC, and only there: the computer drives, and
//! says that it didn't.
//!
//! `cargo run --release -p server --example boards -- PORT play` hands in a round and shows
//! the board, `show` only shows it, and `flood SECONDS` measures a match while others hand
//! in as much as they can.

use std::{
    sync::atomic::{AtomicU32, Ordering::Relaxed},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use futures_util::{SinkExt, StreamExt};
use identity::{
    Identity,
    boards::{Card, Shown, Week},
};
use protocol::*;
use sim::{CarKind, Harm, Input, Phase as Play_, Recorder, Recording, Road, Weather, bot};
use tokio::{net::TcpStream, time::sleep};
use tokio_tungstenite::{WebSocketStream, client_async, tungstenite::{Message, client::IntoClientRequest}};

type Socket = WebSocketStream<TcpStream>;

async fn dial(port: u16, door: &str) -> Option<Socket> {
    let stream = TcpStream::connect(("127.0.0.1", port)).await.ok()?;
    stream.set_nodelay(true).ok()?;
    let mut request = format!("ws://127.0.0.1:{port}/{door}").into_client_request().ok()?;
    // With `TRUST_PROXY=1` every connection comes from somewhere else, which is the worst case.
    static LAST: AtomicU32 = AtomicU32::new(1);
    let from = std::net::Ipv4Addr::from(0x0a00_0000 + LAST.fetch_add(1, Relaxed));
    request.headers_mut().insert("X-Forwarded-For", from.to_string().parse().ok()?);
    Some(client_async(request, stream).await.ok()?.0)
}

async fn hear(socket: &mut Socket) -> Option<Vec<u8>> {
    match socket.next().await? {
        Ok(Message::Binary(bytes)) => Some(bytes.to_vec()),
        _ => None,
    }
}

async fn ask(socket: &mut Socket, ask: Ask) -> Option<Reply> {
    socket.send(Message::Binary(encode_ask(&ask).into())).await.ok()?;
    decode_reply(&hear(socket).await?).ok()
}

fn round(week: &Week, density: u8, late: u32) -> Recording {
    let (road, mode) = (Road::LongDrive, sim::Mode::Race);
    let seed = week.seed(road, mode, density);
    let setup = sim::Setup { road, mode, density, car: CarKind::Coupe, harm: Harm::Normal, weather: Weather::Clear, tires: Default::default(), seed };
    let (mut world, mut recorder) = (setup.world(), Recorder::new(setup));
    while world.phase != Play_::Done {
        let wanted = if world.played < late { Input::default() } else { bot::drive(&world) };
        let input = recorder.take(wanted);
        world.step(input, &mut Vec::new());
    }
    recorder.finish(&world).expect("a whole round")
}

fn card(player: &Identity, name: &str) -> Vec<u8> {
    let at = SystemTime::now().duration_since(UNIX_EPOCH).expect("a clock").as_secs();
    Card { at, shown: Shown::Name, name: name.into() }.sign(player).expect("signed")
}

async fn week(port: u16) -> Option<(Socket, Week)> {
    let mut desk = dial(port, "boards").await?;
    decode_desk(&hear(&mut desk).await?).ok()?;
    let Reply::Week(note) = ask(&mut desk, Ask::Week).await? else { return None };
    Some((desk, Week::open(&note).ok()?.1))
}

/// Two players in a room. Gives how late each answer to a ping was, in ms.
async fn play(port: u16, seconds: u64) -> Vec<f32> {
    let hello = |enter| Hello { name: "Ping".into(), car: 0, look: Look::default(), password: Password::default(), enter };
    let mut sockets = Vec::new();
    let mut code = None;
    for _ in 0..2 {
        let enter = match &code {
            None => Enter::Create { name: String::new(), password: Password::default() },
            Some(code) => Enter::Join { code: String::clone(code), password: Password::default() },
        };
        let mut socket = dial(port, "play").await.expect("a server");
        socket.send(Message::Binary(encode_hello(&hello(enter)).into())).await.expect("sent");
        let greeting = hear(&mut socket).await.expect("a greeting");
        let Ok(Greeting::Welcome { room, .. }) = decode_greeting(&greeting) else { panic!("not let in") };
        code = Some(room.code);
        socket.send(Message::Binary(encode(&ToServer::Ready(true)).into())).await.expect("sent");
        sockets.push(socket);
    }
    sleep(Duration::from_millis(300)).await;
    sockets[0].send(Message::Binary(encode(&ToServer::Start).into())).await.expect("sent");
    let began = Instant::now();
    let mut late = Vec::new();
    let mut playing = false;
    let mut pings = tokio::time::interval(Duration::from_millis(20));
    let (first, second) = sockets.split_at_mut(1);
    while began.elapsed() < Duration::from_secs(seconds) {
        tokio::select! {
            _ = pings.tick() => {
                let now = began.elapsed().as_micros() as u64;
                first[0].send(Message::Binary(encode(&ToServer::Ping(now)).into())).await.expect("sent");
            }
            _ = second[0].next() => {}
            bytes = hear(&mut first[0]) => match decode_to_client(&bytes.expect("the match goes on")) {
                Ok(ToClient::Pong { sent, .. }) => late.push((began.elapsed().as_micros() as u64 - sent) as f32 / 1000.0),
                Ok(ToClient::Room(room)) => playing |= matches!(room.phase, Phase::Playing { .. }),
                _ => {}
            }
        }
    }
    assert!(playing, "the match started");
    late.sort_by(f32::total_cmp);
    late
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let port: u16 = args.first().and_then(|a| a.parse().ok()).expect("a port");
    let what = args.get(1).map_or("show", |a| a);
    let (mut desk, now) = week(port).await.expect("a server with leaderboards");
    if what == "play" {
        for (name, late) in [("Robin", 0), ("Mika", 500), ("Jo", 1100)] {
            let player = Identity::new().expect("a key");
            let round = player.sign_recording(&round(&now, 1, late)).expect("signed");
            let mut reply = ask(&mut desk, Ask::HandIn { round, card: card(&player, name) }).await;
            while let Some(Reply::HandedIn(Verdict::Waiting(n))) = reply {
                println!("{name}: after {n} others");
                reply = hear(&mut desk).await.and_then(|b| decode_reply(&b).ok());
            }
            println!("{name}: {reply:?}");
        }
    }
    if what == "flood" {
        let seconds = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(15);
        let report = |what: &str, late: &[f32]| {
            let at = |share: f32| late[((late.len() - 1) as f32 * share) as usize];
            println!("{what}: {} pings, half under {:.2} ms, 99% under {:.2} ms, the worst {:.2} ms", late.len(), at(0.5), at(0.99), at(1.0));
        };
        report("a match alone", &play(port, seconds).await);
        // Everyone has a key of their own, and rounds that are true and take the longest.
        let rounds: Vec<Recording> = (0..6).map(|i| round(&now, 2, i * 40)).collect();
        let (asked, taken) = (&*Box::leak(Box::new(AtomicU32::new(0))), &*Box::leak(Box::new(AtomicU32::new(0))));
        for i in 0..60 {
            let round = rounds[i % rounds.len()].clone();
            tokio::spawn(async move {
                loop {
                    let Some(mut desk) = dial(port, "boards").await else {
                        sleep(Duration::from_millis(5)).await;
                        continue;
                    };
                    let _ = hear(&mut desk).await;
                    loop {
                        let player = Identity::new().expect("a key");
                        let (round, card) = (player.sign_recording(&round).expect("signed"), card(&player, "Flood"));
                        asked.fetch_add(1, Relaxed);
                        match ask(&mut desk, Ask::HandIn { round, card }).await {
                            Some(Reply::HandedIn(Verdict::Waiting(_))) => drop(taken.fetch_add(1, Relaxed)),
                            Some(_) => {}
                            None => break,
                        }
                    }
                }
            });
        }
        report("the same in a flood", &play(port, seconds).await);
        println!("{} rounds handed in, {} of them taken", asked.load(Relaxed), taken.load(Relaxed));
        return;
    }
    let board = Board { solo: true, rules: sim::RULES, road: 0, mode: Mode::Race, density: 1, damage: 1, weather: 0 };
    let query = Query { board, when: When::Week(now.number), class: Class::Cars, friends: false, me: None };
    if let Some(Reply::Board(listing)) = ask(&mut desk, Ask::Board(query, Vec::new())).await {
        println!("{} on the board", listing.total);
        for r in listing.rows {
            println!("{:>3}. {:<16} {:.2} s", r.rank, r.name, f64::from(r.ticks) / f64::from(sim::TICK_RATE));
        }
    }
}
