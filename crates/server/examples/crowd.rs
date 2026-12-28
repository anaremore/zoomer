//! So many fake players in lobbies of four, to see what a server costs.
//!     cargo run --release -p server --example crowd -- 127.0.0.1:8080 100 40
//! With a number after that everybody has voice chat on, and so many in each lobby talk all the time.

use std::{
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::{Duration, Instant},
};

use futures_util::{SinkExt, StreamExt};
use protocol::*;
use tokio::net::TcpStream;
use tokio_tungstenite::{WebSocketStream, client_async, tungstenite::{Message, client::IntoClientRequest}};

type Socket = WebSocketStream<TcpStream>;

static NEWS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static SENT: AtomicU64 = AtomicU64::new(0);
static MOVED: AtomicU64 = AtomicU64::new(0);
static HEARD: AtomicU64 = AtomicU64::new(0);
static LOST: AtomicU64 = AtomicU64::new(0);
static VOICES: std::sync::Mutex<Vec<(usize, Listen)>> = std::sync::Mutex::new(vec![]);
static TRIPS: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(vec![]);

/// Behind a proxy, as it were: every lobby comes from a home of its own.
async fn connect(address: &str, home: usize, door: &str) -> Option<Socket> {
    let stream = TcpStream::connect(address).await.ok()?;
    stream.set_nodelay(true).ok()?;
    let mut request = format!("ws://{address}/{door}").into_client_request().ok()?;
    request.headers_mut().insert("x-forwarded-for", format!("10.1.{}.{}", home / 250, home % 250 + 1).parse().ok()?);
    Some(client_async(request, stream).await.ok()?.0)
}

async fn talk(mut socket: Socket, talks: bool, until: Instant) {
    let mut flow = Flow::new(Instant::now());
    let mut frame = tokio::time::interval(Duration::from_millis(20));
    let mut number = 0;
    while Instant::now() < until {
        tokio::select! {
            incoming = socket.next() => {
                let Some(Ok(Message::Binary(bytes))) = incoming else {
                    LOST.fetch_add(1, Relaxed);
                    return;
                };
                let voice = decode_voice(&bytes).unwrap();
                HEARD.fetch_add(voice.frames.len() as u64, Relaxed);
                flow.heard(&voice);
            }
            _ = frame.tick() => {
                let said = Spoken { from: 0, number, last: false, sound: [1; 60].into() };
                number = number.wrapping_add(1);
                let ready = if talks { vec![said] } else { vec![] };
                if let Some(bytes) = flow.next(ready, Instant::now()) && socket.send(Message::Binary(bytes.into())).await.is_err() {
                    LOST.fetch_add(1, Relaxed);
                    return;
                }
            }
        }
    }
}

async fn enter(address: &str, home: usize, name: String, enter: Enter) -> Option<(Socket, u8, Room)> {
    let mut socket = connect(address, home, "play").await?;
    let hello = Hello { name, car: 0, look: Look::default(), password: Password::default(), enter };
    socket.send(Message::Binary(encode_hello(&hello).into())).await.ok()?;
    let Some(Ok(Message::Binary(bytes))) = socket.next().await else { return None };
    match decode_greeting(&bytes) {
        Ok(Greeting::Welcome { you, room, token, .. }) => {
            VOICES.lock().unwrap().push((home, Listen { code: room.code.clone(), token }));
            Some((socket, you, room))
        }
        other => {
            eprintln!("{other:?}");
            None
        }
    }
}

async fn say(socket: &mut Socket, message: ToServer) -> bool {
    socket.send(Message::Binary(encode(&message).into())).await.is_ok()
}

async fn drive(mut socket: Socket, you: u8, mut room: Room, people: usize, until: Instant) {
    let base = Instant::now();
    let mut seen = 0;
    // Server time minus ours.
    let (mut offset, mut told) = (0i64, 0);
    let mut car: Option<(u32, Car, u16)> = None;
    let mut asked = false;
    let mut frame = tokio::time::interval(Duration::from_micros(16_667));
    let mut ping = tokio::time::interval(Duration::from_secs(1));
    say(&mut socket, ToServer::Ready(true)).await;
    while Instant::now() < until {
        tokio::select! {
            incoming = socket.next() => {
                let Some(Ok(Message::Binary(bytes))) = incoming else {
                    LOST.fetch_add(1, Relaxed);
                    return;
                };
                BYTES.fetch_add(bytes.len() as u64, Relaxed);
                match decode_to_client(&bytes) {
                    Ok(ToClient::News(news)) => {
                        seen = news.number;
                        NEWS.fetch_add(1, Relaxed);
                        MOVED.fetch_add(news.cars.len() as u64, Relaxed);
                    }
                    Ok(ToClient::Pong { sent, server }) => {
                        let now = base.elapsed().as_micros() as u64;
                        TRIPS.lock().unwrap().push((now - sent) as u32);
                        offset = server as i64 - ((now + sent) / 2) as i64;
                        say(&mut socket, ToServer::Echo(server)).await;
                    }
                    Ok(ToClient::Room(new)) => room = new,
                    Ok(ToClient::Closed(why)) => {
                        eprintln!("closed: {why:?}");
                        LOST.fetch_add(1, Relaxed);
                        return;
                    }
                    _ => {}
                }
                if you == room.host && !asked && room.phase == Phase::Lobby
                    && room.players.len() == people && room.players.iter().all(|p| p.ready)
                {
                    asked = true;
                    say(&mut socket, ToServer::Start).await;
                }
            }
            _ = ping.tick() => { say(&mut socket, ToServer::Ping(base.elapsed().as_micros() as u64)).await; }
            _ = frame.tick() => {
                let Phase::Playing { number, start, .. } = room.phase else { continue };
                if offset == 0 { continue }
                let Some(me) = room.players.iter().find(|p| p.id == you && p.playing) else { continue };
                if car.is_none_or(|c| c.0 != number) {
                    let world = sim::World::new(room.setup.seed, sim::SPACINGS[room.setup.density as usize])
                        .with_road(sim::Road::from_index(room.setup.road))
                        .with_car(sim::CarKind::from_index(me.car))
                        .with_slot(me.slot as usize);
                    let ride = world.own(me.slot as usize) as u16;
                    car = Some((number, Car::of(&world.car, 0.0, 0.0), ride));
                }
                let Some((_, at, ride)) = car else { continue };
                let now = base.elapsed().as_micros() as i64 + offset - start as i64;
                let tick = (now.max(0) * 240 / 1_000_000) as u32;
                if tick <= told { continue }
                told = tick;
                // The real game sends 15 a second before the start and 60 after it.
                let gone = tick.saturating_sub(sim::GO_TICK) as f32 / 240.0;
                if gone == 0.0 && tick % 16 > 3 { continue }
                let speed = (gone * 6.0).min(40.0);
                let s = if gone < 6.67 { 3.0 * gone * gone } else { 133.0 + (gone - 6.67) * 40.0 };
                let body = Body::Driving(Car { s: at.s + (s * 100.0) as i32, speed: (speed * 100.0) as i16, ..at });
                let state = State { tick, ride, body, ..State::default() };
                SENT.fetch_add(1, Relaxed);
                if !say(&mut socket, ToServer::Play(Play { seen, state: Some(state), ..Play::default() })).await {
                    LOST.fetch_add(1, Relaxed);
                    return;
                }
            }
        }
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (address, lobbies, seconds) = (args[0].clone(), args[1].parse::<usize>().unwrap(), args[2].parse::<u64>().unwrap());
    let people = 4;
    let mut all = tokio::task::JoinSet::new();
    let mut made = 0;
    let began = Instant::now();
    let until = began + Duration::from_secs(seconds) + Duration::from_millis(12 * lobbies as u64);
    for l in 0..lobbies {
        let create = Enter::Create { name: String::new(), password: Password::default() };
        let Some((socket, you, room)) = enter(&address, l, format!("L{l}"), create).await else { continue };
        let code = room.code.clone();
        made += 1;
        all.spawn(drive(socket, you, room, people, until));
        for p in 1..people {
            let join = Enter::Join { code: code.clone(), password: Password::default() };
            let Some((socket, you, room)) = enter(&address, l, format!("L{l}P{p}"), join).await else { continue };
            made += 1;
            all.spawn(drive(socket, you, room, people, until));
        }
    }
    if let Some(talkers) = args.get(3).map(|n| n.parse::<usize>().unwrap()) {
        for (i, (home, listen)) in std::mem::take(&mut *VOICES.lock().unwrap()).into_iter().enumerate() {
            let mut socket = connect(&address, home, "voice").await.unwrap();
            socket.send(Message::Binary(encode_listen(&listen).into())).await.unwrap();
            all.spawn(talk(socket, i % people < talkers, until));
        }
    }
    println!("{made} people after {:.1} s", began.elapsed().as_secs_f32());
    let read = || [&SENT, &NEWS, &BYTES, &MOVED, &HEARD].map(|a| a.load(Relaxed) as f64);
    // Everybody is on the road by then.
    tokio::time::sleep_until((until - Duration::from_secs(20)).into()).await;
    TRIPS.lock().unwrap().clear();
    let (before, from) = (read(), Instant::now());
    println!("MEASURE");
    tokio::time::sleep(Duration::from_secs(15)).await;
    let (after, time) = (read(), from.elapsed().as_secs_f64());
    println!("DONE");
    let each = |i: usize| (after[i] - before[i]) / time / made as f64;
    println!("each a second: sent {:.1}, news {:.1}, positions of others {:.1}, {:.1} kB received, pieces of voice {:.1}", each(0), each(1), each(3), each(2) / 1000.0, each(4));
    let mut trips = TRIPS.lock().unwrap().clone();
    trips.sort();
    let at = |part: f64| trips[((trips.len() - 1) as f64 * part) as usize] as f64 / 1000.0;
    println!("there and back: half {:.1} ms, 95 % {:.1} ms, 99 % {:.1} ms, worst {:.1} ms; lost {}", at(0.5), at(0.95), at(0.99), at(1.0), LOST.load(Relaxed));
    while all.join_next().await.is_some() {}
}
