//! The voice connection, on a thread of its own. It comes and goes without the
//! game noticing.

use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use futures_util::{SinkExt, StreamExt};
use protocol::{Flow, Listen, MAX_VOICE, SPOKEN_AT_ONCE, Spoken};
use tokio::{
    sync::{
        Notify,
        mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    },
    time::{sleep, timeout},
};
use tokio_tungstenite::tungstenite::Message;

use crate::{
    audio::{Ear, Packet},
    net::dial,
    voice::lips::Lips,
};

const SILENCE: Duration = Duration::from_secs(7);
/// Frames that wait for the line. Older ones make room: 0.2 s.
const KEPT: usize = 10;

/// What we say, on its way to the others.
#[derive(Default)]
pub struct Mouth {
    waiting: Mutex<VecDeque<Spoken>>,
    changed: Notify,
    connected: AtomicBool,
}

impl Mouth {
    pub fn say(&self, frame: Spoken) {
        if !self.connected.load(Relaxed) {
            return;
        }
        let mut waiting = self.waiting.lock().unwrap();
        while waiting.len() >= KEPT {
            waiting.pop_front();
        }
        waiting.push_back(frame);
        self.changed.notify_one();
    }

    fn take(&self) -> Vec<Spoken> {
        let mut waiting = self.waiting.lock().unwrap();
        let some = waiting.len().min(SPOKEN_AT_ONCE);
        waiting.drain(..some).collect()
    }

    fn connect(&self, on: bool) {
        self.waiting.lock().unwrap().clear();
        self.connected.store(on, Relaxed);
    }
}

/// When somebody was last heard, by player.
pub type Heard = Arc<Mutex<Vec<(u8, Instant)>>>;

/// A room to listen in: the server's address, and who we are there.
#[derive(Clone, PartialEq)]
pub struct Place {
    pub server: String,
    pub code: String,
    pub token: protocol::Token,
}

pub struct Line {
    pub place: Place,
    /// Hangs up when dropped.
    _stay: UnboundedSender<()>,
}

impl Line {
    pub fn open(place: Place, mouth: Arc<Mouth>, ear: Option<Ear>, heard: Heard, lips: Arc<Lips>) -> Self {
        let (stay, left) = unbounded_channel();
        let here = place.clone();
        std::thread::Builder::new()
            .name("voice".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
                if let Ok(runtime) = runtime {
                    runtime.block_on(keep(&here, &mouth, ear.as_ref(), &heard, &lips, left));
                }
            })
            .expect("threads can be started");
        Self { place, _stay: stay }
    }
}

async fn keep(place: &Place, mouth: &Mouth, ear: Option<&Ear>, heard: &Heard, lips: &Lips, mut left: UnboundedReceiver<()>) {
    let talk = async {
        let mut pause = Duration::from_millis(500);
        loop {
            let began = Instant::now();
            // Whatever happened, the game's own connection is the one that tells.
            let _ = converse(place, mouth, ear, heard, lips).await;
            mouth.connect(false);
            pause = if began.elapsed() > SILENCE { Duration::from_millis(500) } else { pause * 2 };
            sleep(pause.min(Duration::from_secs(8))).await;
        }
    };
    tokio::select! {
        () = talk => {}
        _ = left.recv() => mouth.connect(false),
    }
}

async fn converse(place: &Place, mouth: &Mouth, ear: Option<&Ear>, heard: &Heard, lips: &Lips) -> Option<()> {
    let mut socket = dial(&place.server, "voice", MAX_VOICE).await.ok()?;
    let listen = Listen { code: place.code.clone(), token: place.token };
    socket.send(Message::Binary(protocol::encode_listen(&listen).into())).await.ok()?;
    mouth.connect(true);
    let mut flow = Flow::new(Instant::now());
    let mut last = Instant::now();
    loop {
        if last.elapsed() > SILENCE {
            return None;
        }
        let ready = if flow.is_free() { mouth.take() } else { Vec::new() };
        if let Some(bytes) = flow.next(ready, Instant::now()) {
            timeout(SILENCE, socket.send(Message::Binary(bytes.into()))).await.ok()?.ok()?;
            continue;
        }
        tokio::select! {
            _ = mouth.changed.notified() => {}
            () = sleep(Duration::from_millis(500)) => {}
            message = socket.next() => {
                last = Instant::now();
                let bytes = match message?.ok()? {
                    Message::Binary(bytes) => bytes,
                    Message::Ping(_) | Message::Pong(_) => continue,
                    _ => return None,
                };
                let voice = protocol::decode_voice(&bytes).ok()?;
                flow.heard(&voice);
                for frame in &voice.frames {
                    if let Some(ear) = ear {
                        // Full only when nothing plays sound.
                        let _ = ear.lock().unwrap().push(Packet::new(frame));
                    }
                    lips.hear(frame);
                    let mut heard = heard.lock().unwrap();
                    heard.retain(|h| h.0 != frame.from);
                    heard.push((frame.from, last));
                }
            }
        }
    }
}
