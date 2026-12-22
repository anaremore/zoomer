//! Follows the server's list of lobbies while the player looks for a game. On
//! its own connection and thread, which close when this is dropped.

use std::{
    sync::{
        Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use futures_util::{SinkExt, StreamExt};
use protocol::{Lobbies, MAX_LIST};
use tokio::{
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    time::sleep,
};
use tokio_tungstenite::tungstenite::Message;

use super::{
    Find, Listing,
    link::{End, dial},
};

/// Also keeps proxies from cutting a line where nothing happens.
const PING_EVERY: Duration = Duration::from_secs(2);
const SILENCE: Duration = Duration::from_secs(7);
const RETRY: Duration = Duration::from_secs(3);

enum Event {
    List(Lobbies),
    Ping(f32),
    /// Out of reach, and why. We keep trying.
    Lost(String),
}

pub struct Browser {
    events: Mutex<Receiver<Event>>,
    /// Closes the connection when dropped.
    _stay: UnboundedSender<()>,
}

impl Browser {
    pub fn open(server: &str) -> Self {
        let (tell, events) = channel();
        let (stay, left) = unbounded_channel();
        let server = server.to_owned();
        std::thread::Builder::new()
            .name("lobbies".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
                if let Ok(runtime) = runtime {
                    runtime.block_on(follow(&server, &tell, left));
                }
            })
            .expect("threads can be started");
        Self { events: Mutex::new(events), _stay: stay }
    }

    pub fn update(&self, listing: &mut Listing) {
        for event in self.events.lock().unwrap().try_iter() {
            match event {
                Event::List(list) => {
                    listing.find = Find::Online;
                    listing.lobbies = list.lobbies;
                    listing.more = list.more;
                    listing.may_create = list.may_create;
                }
                Event::Ping(ms) => listing.ping_ms = Some(ms),
                // What was there may be long gone.
                Event::Lost(why) => *listing = Listing { find: Find::Offline(why), ..Listing::default() },
            }
        }
    }
}

async fn follow(server: &str, tell: &Sender<Event>, mut left: UnboundedReceiver<()>) {
    let look = async {
        loop {
            let why = match watch(server, tell).await {
                End::Final(why) | End::Lost(why) => why,
                End::Left | End::Refused(_) => String::new(),
            };
            let _ = tell.send(Event::Lost(why));
            sleep(RETRY).await;
        }
    };
    tokio::select! {
        () = look => {}
        _ = left.recv() => {}
    }
}

/// Until something goes wrong.
async fn watch(server: &str, tell: &Sender<Event>) -> End {
    let mut socket = match dial(server, "lobbies", MAX_LIST).await {
        Ok(socket) => socket,
        Err(end) => return end,
    };
    let lost = || End::Lost("The connection to the server was lost.".into());
    let base = Instant::now();
    let (mut next_ping, mut heard) = (base, base);
    loop {
        tokio::select! {
            message = socket.next() => {
                heard = Instant::now();
                match message {
                    Some(Ok(Message::Binary(bytes))) => match protocol::decode_lobbies(&bytes) {
                        Ok(list) => drop(tell.send(Event::List(list))),
                        Err(error) => return End::Final(error.text().into()),
                    },
                    Some(Ok(Message::Pong(sent))) => {
                        if let Ok(sent) = <[u8; 8]>::try_from(&sent[..]) {
                            let sent = Duration::from_micros(u64::from_le_bytes(sent));
                            let took = base.elapsed().saturating_sub(sent);
                            let _ = tell.send(Event::Ping(took.as_secs_f32() * 1000.0));
                        }
                    }
                    Some(Ok(Message::Ping(_))) => {}
                    _ => return lost(),
                }
            }
            () = sleep(next_ping.saturating_duration_since(Instant::now())) => {
                next_ping = Instant::now() + PING_EVERY;
                let sent = (base.elapsed().as_micros() as u64).to_le_bytes();
                if heard.elapsed() > SILENCE || socket.send(Message::Ping(sent.to_vec().into())).await.is_err() {
                    return lost();
                }
            }
        }
    }
}
