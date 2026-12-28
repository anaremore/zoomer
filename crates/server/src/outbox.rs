//! What is waiting to be sent to one player. Nothing here can grow: there is
//! one slot for the room, for each player, for each ball and for each vehicle on
//! the road, and a few for chat. Something newer replaces what has not been sent yet.

use std::{
    collections::VecDeque,
    sync::Mutex,
    time::{Duration, Instant},
};

use protocol::{
    Bump, Emote, Greeting, Line, MOVES_AT_ONCE, Move, News, Notice, Pursuit, Refusal, Report, Room, Signal, State, ToClient, encode,
};
use tokio::sync::Notify;

use crate::traffic;

/// News goes out at once, unless the last of it went out less than this ago. Then
/// several players' updates share one packet.
const NEWS_EVERY: Duration = Duration::from_millis(15);
/// Messages on their way that the player hasn't confirmed yet. Past this, half a
/// second's worth or more, the connection is stuck and we wait. Buffers in the
/// network or the proxy would otherwise fill up with old positions.
const MAX_IN_FLIGHT: u16 = 64;
/// Lines of chat kept for a player who isn't getting any, and for who joins later.
pub const CHAT_KEPT: usize = 20;
/// Hits by other players kept for one who isn't getting any.
const BUMPS_KEPT: usize = 6;

#[derive(Default)]
pub struct Outbox {
    waiting: Mutex<Waiting>,
    changed: Notify,
    /// The game at the other end came in by `protocol::KNOWS`.
    knows: std::sync::atomic::AtomicBool,
}

#[derive(Default)]
struct Waiting {
    greeting: Option<Greeting>,
    results: Option<Room>,
    room: Option<Room>,
    notice: Option<Notice>,
    pong: Option<ToClient>,
    signals: Option<Vec<(u8, Signal)>>,
    chat: VecDeque<Line>,
    /// Only the latest of each player: whoever is stuck doesn't get a row of old ones.
    emotes: Vec<(u8, Option<Emote>)>,
    states: Vec<(u8, State)>,
    balls: Vec<(u8, Report)>,
    moves: Vec<traffic::News>,
    bumps: VecDeque<Bump>,
    pursuit: Option<Pursuit>,
    solid: u8,
    quick: u8,
    seats: u8,
    /// One of these three has changed since it was last sent.
    changes: bool,
    heard: u16,
    /// `heard` is news too. The one before it was `told`.
    answer: bool,
    told: u16,
    sent: u16,
    confirmed: u16,
    last_news: Option<Instant>,
    closed: Option<Refusal>,
    /// Whoever sends knows when to look again by themselves.
    sleeps: bool,
}

/// The same before it is written down, for the bots.
pub enum Due {
    Greeting(Greeting),
    Message(ToClient),
    Closed(Refusal),
    Wait(Option<Duration>),
}

#[derive(Debug, PartialEq)]
pub enum Next {
    Send(Vec<u8>),
    /// The last message: send it and hang up.
    SendAndClose(Vec<u8>),
    Wait(Option<Duration>),
}

impl Outbox {
    /// For a game that understands why somebody is banned.
    pub fn knowing() -> Self {
        Self { knows: true.into(), ..Self::default() }
    }

    /// As this game can read it.
    pub fn fit(&self, why: Refusal) -> Refusal {
        if self.knows.load(std::sync::atomic::Ordering::Relaxed) { why } else { why.plain() }
    }

    /// Something that goes out with the next news. Whoever waits for that already has no need to be woken.
    fn news(&self, change: impl FnOnce(&mut Waiting)) {
        let mut w = self.waiting.lock().unwrap();
        change(&mut w);
        let sleeps = w.sleeps;
        drop(w);
        if !sleeps {
            self.changed.notify_one();
        }
    }

    fn put(&self, change: impl FnOnce(&mut Waiting)) {
        change(&mut self.waiting.lock().unwrap());
        self.changed.notify_one();
    }

    pub fn greeting(&self, greeting: Greeting) {
        self.put(|w| w.greeting = Some(greeting));
    }

    pub fn results(&self, card: Room) {
        self.put(|w| w.results = Some(card));
    }

    pub fn room(&self, room: Room) {
        self.put(|w| w.room = Some(room));
    }

    /// A match begins, or the next round of one, and its clock starts anew. Whatever still waits here is about the old
    /// one, and would come after the new room and look newer than all that is really new.
    pub fn new_match(&self) {
        self.put(|w| {
            w.emotes.clear();
            w.states.clear();
            w.balls.clear();
            w.moves.clear();
            w.bumps.clear();
            (w.pursuit, w.solid, w.quick, w.seats, w.changes) = (None, 0, 0, 0, false);
        });
    }

    pub fn notice(&self, notice: Notice) {
        self.put(|w| w.notice = Some(notice));
    }

    pub fn chat(&self, line: Line) {
        self.put(|w| {
            if w.chat.len() >= CHAT_KEPT {
                w.chat.pop_front();
            }
            w.chat.push_back(line);
        });
    }

    pub fn emote(&self, from: u8, emote: Option<Emote>) {
        self.put(|w| keep(&mut w.emotes, (from, emote), |e| e.0 == from));
    }

    pub fn pong(&self, sent: u64, server: u64) {
        self.put(|w| w.pong = Some(ToClient::Pong { sent, server }));
    }

    pub fn signals(&self, all: Vec<(u8, Signal)>) {
        self.put(|w| w.signals = Some(all));
    }

    pub fn state(&self, player: u8, state: State) {
        self.news(|w| keep(&mut w.states, (player, state), |s| s.0 == player));
    }

    pub fn ball(&self, owner: u8, report: Report) {
        self.news(|w| keep(&mut w.balls, (owner, report), |b| b.0 == owner));
    }

    pub fn moves(&self, news: &[traffic::News]) {
        if !news.is_empty() {
            self.news(|w| news.iter().for_each(|n| keep(&mut w.moves, *n, |m| m.0 == n.0)));
        }
    }

    /// Whose cars are solid for the player, and whose balls can be hit on the putting course.
    pub fn solid(&self, slots: u8, quick: u8) {
        self.news(|w| {
            w.changes |= (w.solid, w.quick) != (slots, quick);
            (w.solid, w.quick) = (slots, quick);
        });
    }

    /// In whose cars there is a seat for the player.
    pub fn seats(&self, slots: u8) {
        self.news(|w| (w.changes, w.seats) = (w.changes || w.seats != slots, slots));
    }

    /// How the chase stands.
    pub fn pursuit(&self, pursuit: Pursuit) {
        self.news(|w| w.pursuit = Some(pursuit));
    }

    pub fn bump(&self, bump: Bump) {
        self.news(|w| {
            // By then the first ones are too old to matter.
            if w.bumps.len() >= BUMPS_KEPT {
                w.bumps.pop_front();
            }
            w.bumps.push_back(bump);
        });
    }

    /// The player's shoves and hits up to this one have been dealt with. Say so
    /// after what came of them.
    pub fn heard(&self, mark: u16) {
        self.news(|w| (w.heard, w.answer) = (mark, true));
    }

    pub fn close(&self, why: Refusal) {
        self.put(|w| w.closed = Some(why));
    }

    pub fn confirm(&self, number: u16) {
        let mut w = self.waiting.lock().unwrap();
        let stuck = w.sent.wrapping_sub(w.confirmed) >= MAX_IN_FLIGHT;
        // Ignore numbers we never sent.
        if w.sent.wrapping_sub(number) <= w.sent.wrapping_sub(w.confirmed) {
            w.confirmed = number;
        }
        drop(w);
        // Otherwise nothing waited for this.
        if stuck {
            self.changed.notify_one();
        }
    }

    pub async fn changed(&self) {
        self.changed.notified().await;
    }

    pub fn next(&self, now: Instant) -> Next {
        match self.due(now) {
            Due::Greeting(greeting) => Next::Send(protocol::encode_greeting(&greeting)),
            Due::Message(message) => Next::Send(encode(&message)),
            Due::Closed(why) => Next::SendAndClose(encode(&ToClient::Closed(self.fit(why)))),
            Due::Wait(time) => Next::Wait(time),
        }
    }

    pub fn due(&self, now: Instant) -> Due {
        let w = &mut *self.waiting.lock().unwrap();
        w.sleeps = false;
        if let Some(greeting) = w.greeting.take() {
            return Due::Greeting(greeting);
        }
        if let Some(why) = w.closed {
            return Due::Closed(why);
        }
        // The results come before the room, which goes on without them.
        let message = if let Some(pong) = w.pong.take() {
            // Nothing may keep the clocks waiting.
            pong
        } else if let Some(card) = w.results.take() {
            ToClient::Results(card)
        } else if let Some(room) = w.room.take() {
            ToClient::Room(room)
        } else if let Some(notice) = w.notice.take() {
            ToClient::Notice(notice)
        } else if let Some(all) = w.signals.take() {
            ToClient::Signals(all)
        } else if let Some(line) = w.chat.pop_front() {
            ToClient::Chat(line)
        } else if !w.emotes.is_empty() {
            let (from, emote) = w.emotes.remove(0);
            ToClient::Emote { from, emote }
        } else if !w.answer && !w.changes && w.pursuit.is_none() && w.bumps.is_empty() && w.states.is_empty() && w.balls.is_empty() && w.moves.is_empty()
            || w.sent.wrapping_sub(w.confirmed) >= MAX_IN_FLIGHT
        {
            return Due::Wait(None);
        } else {
            let since = w.last_news.map_or(NEWS_EVERY, |t| now.saturating_duration_since(t));
            if since < NEWS_EVERY {
                w.sleeps = true;
                return Due::Wait(Some(NEWS_EVERY - since));
            }
            w.last_news = Some(now);
            w.changes = false;
            w.sent = w.sent.wrapping_add(1);
            let some = w.moves.len().min(MOVES_AT_ONCE);
            let moves: Vec<_> = w.moves.drain(..some).collect();
            let tick = moves.iter().map(|m| m.1).max().unwrap_or(0);
            // With more still to come, the answer waits for it.
            w.answer &= !w.moves.is_empty();
            ToClient::News(News {
                number: w.sent,
                heard: if w.answer { w.told } else { w.heard },
                cars: std::mem::take(&mut w.states),
                balls: std::mem::take(&mut w.balls),
                tick,
                solid: w.solid,
                quick: w.quick,
                seats: w.seats,
                pursuit: w.pursuit.take(),
                bumps: w.bumps.drain(..).collect(),
                moves: moves
                    .iter()
                    .map(|&(vehicle, at, now)| Move { vehicle, ago: tick - at, now })
                    .collect(),
            })
        };
        if !w.answer {
            w.told = w.heard;
        }
        Due::Message(message)
    }
}

fn keep<T>(list: &mut Vec<T>, new: T, same: impl Fn(&T) -> bool) {
    match list.iter_mut().find(|t| same(t)) {
        Some(old) => *old = new,
        None => list.push(new),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn news(next: Next) -> Option<News> {
        match next {
            Next::Send(bytes) => match protocol::decode_to_client(&bytes) {
                Ok(ToClient::News(news)) => Some(news),
                other => panic!("{other:?}"),
            },
            _ => None,
        }
    }

    #[test]
    fn a_stuck_player_gets_only_the_latest_positions() {
        let outbox = Outbox::default();
        let start = Instant::now();
        let mut sent = 0;
        // Two others send for 20 s while nothing is confirmed.
        for tick in 0..500u32 {
            for player in [1, 2] {
                outbox.state(player, State { tick, ..State::default() });
                outbox.ball(player, Report { tick, ..Report::default() });
            }
            if news(outbox.next(start + Duration::from_millis(40) * tick)).is_some() {
                sent += 1;
            }
        }
        assert_eq!(sent, MAX_IN_FLIGHT);
        // Once it catches up it gets one message, with the newest of each.
        outbox.confirm(9999);
        let later = start + Duration::from_secs(30);
        assert_eq!(outbox.next(later), Next::Wait(None), "made-up numbers don't count");
        outbox.confirm(sent);
        let got = news(outbox.next(later)).unwrap();
        assert_eq!(got.cars.iter().map(|s| (s.0, s.1.tick)).collect::<Vec<_>>(), [(1, 499), (2, 499)]);
        assert_eq!(got.balls.iter().map(|b| (b.0, b.1.tick)).collect::<Vec<_>>(), [(1, 499), (2, 499)]);
        assert_eq!(outbox.next(later), Next::Wait(None));
    }
}
