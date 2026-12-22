//! Letters between players that wait for somebody who isn't here. Everything has a limit,
//! and nobody hears of one except by being told that they wrote too many.

use std::{
    collections::HashMap,
    net::IpAddr,
    time::Instant,
};

use protocol::Who;

use crate::limits::{Bucket, network};

/// Letters are kept for this long, in seconds.
pub const KEPT_FOR: u64 = 30 * 24 * 60 * 60;
/// All together, for one reader, and by one writer.
pub const MOST: usize = 4000;
const MOST_FOR: usize = 50;
const MOST_BY: usize = 30;
/// New letters: how many at once, and how many in a second after that.
const BY_ONE: (f64, f64) = (30.0, 1.0 / 300.0);
const FROM_ONE_ADDRESS: (f64, f64) = (60.0, 1.0 / 60.0);
const BY_ALL: (f64, f64) = (300.0, 1.0);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub writer: Who,
    pub reader: Who,
    /// Of the question, as in the letter.
    pub number: [u8; 16],
    pub signed: Vec<u8>,
    pub at: u64,
}

/// What has to change on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Keep(Kept),
    Drop { writer: Who, reader: Who },
}

pub struct Letters {
    /// By reader.
    waiting: HashMap<Who, Vec<Kept>>,
    count: usize,
    writers: HashMap<Who, Bucket>,
    addresses: HashMap<IpAddr, Bucket>,
    all: Bucket,
}

impl Letters {
    pub fn new(now: Instant) -> Self {
        Self { waiting: HashMap::new(), count: 0, writers: HashMap::new(), addresses: HashMap::new(), all: bucket(BY_ALL, now) }
    }

    /// Whether this player may send another one now.
    pub fn admits(&mut self, writer: Who, from: IpAddr, now: Instant) -> bool {
        if self.writers.len() > 5000 {
            self.writers.retain(|_, b| !b.is_full(now));
        }
        if self.addresses.len() > 5000 {
            self.addresses.retain(|_, b| !b.is_full(now));
        }
        // Whoever has none left takes nothing from the others.
        self.writers.entry(writer).or_insert_with(|| bucket(BY_ONE, now)).take(now)
            && self.addresses.entry(network(from)).or_insert_with(|| bucket(FROM_ONE_ADDRESS, now)).take(now)
            && self.all.take(now)
    }

    /// Keeps a letter in place of an older one to the same reader. If there is no room, it
    /// is not kept, and the game of the writer will send it again.
    pub fn keep(&mut self, new: Kept) -> Vec<Change> {
        let (writer, reader) = (new.writer, new.reader);
        let mut changes = self.drop_from(writer, reader, None);
        let by_writer = self.waiting.values().flatten().filter(|k| k.writer == writer).count();
        let list = self.waiting.entry(reader).or_default();
        if self.count < MOST && by_writer < MOST_BY && list.len() < MOST_FOR {
            self.count += 1;
            list.push(new.clone());
            // The new one takes the place of the old one on disk too.
            changes = vec![Change::Keep(new)];
        } else if list.is_empty() {
            self.waiting.remove(&reader);
        }
        changes
    }

    /// From the file, when the server starts. Returns those that are new here.
    pub fn load(&mut self, mut kept: Vec<Kept>) -> Vec<Kept> {
        // What came in since then is newer.
        kept.retain(|k| {
            let newer = self.for_reader(k.reader).any(|w| w.writer == k.writer);
            !newer && !self.keep(k.clone()).is_empty()
        });
        kept
    }

    pub fn for_reader(&self, reader: Who) -> impl Iterator<Item = &Kept> {
        self.waiting.get(&reader).into_iter().flatten()
    }

    /// With a number, only the letter about that question.
    pub fn drop_from(&mut self, writer: Who, reader: Who, number: Option<[u8; 16]>) -> Vec<Change> {
        let Some(list) = self.waiting.get_mut(&reader) else { return Vec::new() };
        let before = list.len();
        list.retain(|k| k.writer != writer || number.is_some_and(|n| k.number != n));
        let gone = before - list.len();
        if list.is_empty() {
            self.waiting.remove(&reader);
        }
        self.count -= gone;
        if gone > 0 { vec![Change::Drop { writer, reader }] } else { Vec::new() }
    }

    /// Those that nobody picked up. The file has its own broom.
    pub fn clean(&mut self, now: u64) {
        self.waiting.retain(|_, list| {
            list.retain(|k| k.at + KEPT_FOR > now);
            !list.is_empty()
        });
        self.count = self.waiting.values().map(Vec::len).sum();
    }
}

fn bucket((burst, rate): (f64, f64), now: Instant) -> Bucket {
    Bucket::new(rate, burst, now)
}
