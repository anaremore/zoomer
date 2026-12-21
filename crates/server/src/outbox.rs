//! What is waiting to be sent to one player. Nothing here can grow: there is
//! one slot for the room, one position per player, a short list of hits, and
//! at most one knock per vehicle on the road.

use std::{
    collections::VecDeque,
    sync::Mutex,
    time::{Duration, Instant},
};

use protocol::{Greeting, Hit, KNOCKS_AT_ONCE, Knock, MAX_PLAYERS, Notice, Refusal, Room, State, ToClient, encode};
use tokio::sync::Notify;

/// Positions are gathered up for this long, so that several players' updates
/// share one packet.
const STATES_EVERY: Duration = Duration::from_millis(30);
/// Position messages on their way that the player hasn't confirmed yet. Past
/// this, about a second's worth, the connection is stuck and we wait. Buffers
/// in the network or the proxy would otherwise fill up with old positions.
const MAX_IN_FLIGHT: u16 = 32;
const MAX_HITS: usize = 16;

#[derive(Default)]
pub struct Outbox {
    waiting: Mutex<Waiting>,
    changed: Notify,
}

#[derive(Default)]
struct Waiting {
    greeting: Option<Greeting>,
    room: Option<Room>,
    notice: Option<Notice>,
    pong: Option<ToClient>,
    hits: VecDeque<(u8, Hit)>,
    knocks: Vec<Knock>,
    states: Vec<(u8, State)>,
    sent: u16,
    confirmed: u16,
    last_states: Option<Instant>,
    closed: Option<Refusal>,
}

#[derive(Debug, PartialEq)]
pub enum Next {
    Send(Vec<u8>),
    /// The last message: send it and hang up.
    SendAndClose(Vec<u8>),
    Wait(Option<Duration>),
}

impl Outbox {
    fn put(&self, change: impl FnOnce(&mut Waiting)) {
        change(&mut self.waiting.lock().unwrap());
        self.changed.notify_one();
    }

    pub fn greeting(&self, greeting: Greeting) {
        self.put(|w| w.greeting = Some(greeting));
    }

    pub fn room(&self, room: Room) {
        self.put(|w| w.room = Some(room));
    }

    pub fn notice(&self, notice: Notice) {
        self.put(|w| w.notice = Some(notice));
    }

    pub fn pong(&self, sent: u64, server: u64) {
        self.put(|w| w.pong = Some(ToClient::Pong { sent, server }));
    }

    pub fn hit(&self, player: u8, hit: Hit) {
        self.put(|w| {
            if w.hits.len() == MAX_HITS {
                w.hits.pop_front();
            }
            w.hits.push_back((player, hit));
        });
    }

    /// These are never dropped. The room sends each vehicle only once.
    pub fn knocks(&self, knocks: &[Knock]) {
        self.put(|w| w.knocks.extend(knocks));
    }

    /// Replaces any older position of the same player.
    pub fn state(&self, player: u8, state: State) {
        self.put(|w| match w.states.iter().position(|s| s.0 == player) {
            Some(slot) => w.states[slot].1 = state,
            None if w.states.len() < MAX_PLAYERS => w.states.push((player, state)),
            None => {}
        });
    }

    pub fn close(&self, why: Refusal) {
        self.put(|w| w.closed = Some(why));
    }

    pub fn confirm(&self, number: u16) {
        self.put(|w| {
            // Ignore numbers we never sent.
            if w.sent.wrapping_sub(number) <= w.sent.wrapping_sub(w.confirmed) {
                w.confirmed = number;
            }
        });
    }

    pub async fn changed(&self) {
        self.changed.notified().await;
    }

    pub fn next(&self, now: Instant) -> Next {
        let w = &mut *self.waiting.lock().unwrap();
        if let Some(greeting) = w.greeting.take() {
            return Next::Send(protocol::encode_greeting(&greeting));
        }
        if let Some(why) = w.closed {
            return Next::SendAndClose(encode(&ToClient::Closed(why)));
        }
        let message = if let Some(room) = w.room.take() {
            ToClient::Room(room)
        } else if let Some(notice) = w.notice.take() {
            ToClient::Notice(notice)
        } else if let Some(pong) = w.pong.take() {
            pong
        } else if !w.knocks.is_empty() {
            let some = w.knocks.len().min(KNOCKS_AT_ONCE);
            ToClient::Knocks(w.knocks.drain(..some).collect())
        } else if let Some((player, hit)) = w.hits.pop_front() {
            ToClient::Hit(player, hit)
        } else if w.states.is_empty() || w.sent.wrapping_sub(w.confirmed) >= MAX_IN_FLIGHT {
            return Next::Wait(None);
        } else {
            let since = w.last_states.map_or(STATES_EVERY, |t| now.saturating_duration_since(t));
            if since < STATES_EVERY {
                return Next::Wait(Some(STATES_EVERY - since));
            }
            w.last_states = Some(now);
            w.sent = w.sent.wrapping_add(1);
            ToClient::States { number: w.sent, states: std::mem::take(&mut w.states) }
        };
        Next::Send(encode(&message))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent_states(next: Next) -> Option<(u16, Vec<(u8, State)>)> {
        match next {
            Next::Send(bytes) => match protocol::decode_to_client(&bytes) {
                Ok(ToClient::States { number, states }) => Some((number, states)),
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
            }
            if sent_states(outbox.next(start + Duration::from_millis(40) * tick)).is_some() {
                sent += 1;
            }
        }
        assert_eq!(sent, MAX_IN_FLIGHT);
        // Once it catches up it gets one message, with the newest of each.
        outbox.confirm(9999);
        let later = start + Duration::from_secs(30);
        assert_eq!(outbox.next(later), Next::Wait(None), "made-up numbers don't count");
        outbox.confirm(sent);
        let (_, states) = sent_states(outbox.next(later)).unwrap();
        assert_eq!(states.iter().map(|s| (s.0, s.1.tick)).collect::<Vec<_>>(), [(1, 499), (2, 499)]);
        assert_eq!(outbox.next(later), Next::Wait(None));
    }
}
