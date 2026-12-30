//! A server for one player, inside their own game: no network, no other people, no records. A mode
//! with a referee is played alone here, by the same rules and against the same bots as anywhere.

use std::{net::Ipv4Addr, sync::{Arc, mpsc::{Receiver, channel}}, time::{Duration, Instant}};

use protocol::{Bots, Hello, House, Refusal, Setup, ToServer};

use crate::{
    Config,
    bots::{Crew, Hired},
    outbox::{Next, Outbox},
    rooms::{Key, Rooms},
};

/// Nobody is made to leave their own home.
const FOREVER: Duration = Duration::from_secs(7 * 24 * 3600);

pub struct Home {
    rooms: Rooms,
    crew: Crew,
    hired: Receiver<Hired>,
    outbox: Arc<Outbox>,
    key: Key,
    /// Until all bots have sat down.
    start: Option<u8>,
    /// Server time from which on the bots have something to do again.
    next: u64,
}

impl Home {
    /// When the time begins. A meet has been going on for a while when it starts, so there has to be some before it.
    pub const BEGINS: Duration = Duration::from_secs(60);

    /// `hello` has to open a lobby. The match starts by itself. The time is `BEGINS`.
    pub fn open(hello: Hello, setup: Setup, bots: Bots) -> Result<Self, Refusal> {
        let config = Config {
            house: House { voice: false, chat: false, early: true, ..House::default() },
            listed: false,
            max_bots: 2 * protocol::MAX_BOTS as usize,
            silence: FOREVER,
            idle: FOREVER,
            away: FOREVER,
            ..Config::default()
        };
        // It begins once all of them are here.
        let bots = Bots { count: bots.count.min(setup.tidy().seats() - 1), ..bots };
        let (crew, hired) = channel();
        let mut rooms = Rooms::new(config).with_crew(crew);
        let outbox = Arc::new(Outbox::default());
        let now = Self::BEGINS.as_micros() as u64;
        let key = rooms.enter(now, Ipv4Addr::LOCALHOST.into(), hello, false, outbox.clone())?;
        for message in [ToServer::Setup(setup), ToServer::Bots(bots)] {
            rooms.receive(now, &key, message)?;
        }
        Ok(Self { rooms, crew: Crew::default(), hired, outbox, key, start: Some(bots.count), next: 0 })
    }

    pub fn receive(&mut self, now: u64, message: ToServer) -> Result<(), Refusal> {
        self.rooms.receive(now, &self.key, message)
    }

    /// Moves everything along. Call about 60 times a second, with server time in microseconds, which
    /// may stand still in between.
    pub fn work(&mut self, now: u64) -> Result<(), Refusal> {
        self.rooms.tick(now);
        for hired in self.hired.try_iter() {
            self.crew.hire(hired);
            self.start = self.start.map(|n| n.saturating_sub(1));
        }
        if self.start == Some(0) {
            self.start = None;
            self.receive(now, ToServer::Ready(true))?;
            self.receive(now, ToServer::Start)?;
        }
        if now >= self.next {
            let mut gone = Vec::new();
            let rooms = &mut self.rooms;
            let wait = self.crew.work(now, |key, message| rooms.receive(now, key, message), |key| gone.push(key.clone()));
            // A little early, as the next call won't come at that very moment.
            self.next = now + (wait.as_micros() as u64).saturating_sub(8000);
            gone.iter().for_each(|key| self.rooms.dismiss(now, key));
        }
        Ok(())
    }

    /// The next message for the player, as it would go over a wire: the greeting first.
    pub fn next(&mut self) -> Option<Vec<u8>> {
        match self.outbox.next(Instant::now()) {
            Next::Send(bytes) | Next::SendAndClose(bytes) => Some(bytes),
            Next::Wait(_) => None,
        }
    }
}
