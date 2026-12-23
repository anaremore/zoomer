//! Talking. Voice has a connection of its own, so that it can never hold up the
//! game. Nothing in it is kept: whatever is late is thrown away.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

use crate::{Error, MAX_TO_SERVER, Token, after_header, decode, encode, with_header};

/// Samples per second, always one channel.
pub const VOICE_RATE: u32 = 48_000;
/// One frame is 20 ms.
pub const VOICE_FRAME: usize = VOICE_RATE as usize / 50;
/// Largest frame, in bytes. At 24 kbit/s they have about 60.
pub const MAX_SPOKEN: usize = 160;
/// Frames in one message.
pub const SPOKEN_AT_ONCE: usize = 8;
/// Messages that may be on their way unconfirmed. More would only wait in line
/// somewhere, and be too old once they get there.
const WINDOW: u16 = 25;
/// Between messages, both ways, when there is nothing to say. Also keeps proxies
/// from cutting the line.
const IDLE: Duration = Duration::from_secs(2);
/// Confirm at least every so many messages.
const CONFIRM: u16 = 5;
/// Nearby players can't be heard from further away than this, in meters.
pub const EARSHOT: f32 = 250.0;

/// The largest message, with room to spare.
pub const MAX_VOICE: usize = 1500;

/// Opens the voice connection of somebody who is in a room.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listen {
    pub code: String,
    pub token: Token,
}

/// 20 ms of somebody talking, compressed with Opus.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spoken {
    /// Filled in by the server.
    pub from: u8,
    pub number: u16,
    /// Then they stop for now.
    pub last: bool,
    /// The same for everyone who hears it.
    pub sound: Arc<[u8]>,
}

/// Never what was said, not even as bytes.
impl std::fmt::Debug for Spoken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} bytes by {}", self.sound.len(), self.from)
    }
}

/// The only message on this connection, both ways.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Voice {
    /// Counts the messages that have frames in them.
    pub number: u16,
    /// Number of the latest one that arrived from the other side.
    pub seen: u16,
    pub frames: Vec<Spoken>,
}

/// Keeps count of what is on its way, the same on both sides.
pub struct Flow {
    /// The number of our latest message, and of the latest that arrived.
    sent: u16,
    confirmed: u16,
    /// The latest message from them, and how many we haven't confirmed.
    seen: u16,
    unconfirmed: u16,
    /// When we last said anything.
    spoke: Instant,
}

impl Flow {
    pub fn new(now: Instant) -> Self {
        Self { sent: 0, confirmed: 0, seen: 0, unconfirmed: 0, spoke: now }
    }

    /// The line isn't stuck, so more would arrive soon.
    pub fn is_free(&self) -> bool {
        self.sent.wrapping_sub(self.confirmed) < WINDOW
    }

    /// The next message, if there is a reason for one. `frames` must be empty while
    /// the line isn't free.
    pub fn next(&mut self, frames: Vec<Spoken>, now: Instant) -> Option<Vec<u8>> {
        let idle = now.saturating_duration_since(self.spoke) >= IDLE;
        if frames.is_empty() && self.unconfirmed < CONFIRM && !idle {
            return None;
        }
        self.sent = self.sent.wrapping_add(u16::from(!frames.is_empty()));
        (self.unconfirmed, self.spoke) = (0, now);
        Some(encode_voice(&Voice { number: self.sent, seen: self.seen, frames }))
    }

    pub fn heard(&mut self, voice: &Voice) {
        // Only ever forward, and never past what was sent.
        if voice.seen.wrapping_sub(self.confirmed) <= self.sent.wrapping_sub(self.confirmed) {
            self.confirmed = voice.seen;
        }
        if !voice.frames.is_empty() {
            self.seen = voice.number;
            self.unconfirmed += 1;
        }
    }
}

pub fn encode_listen(listen: &Listen) -> Vec<u8> {
    with_header(listen)
}

pub fn decode_listen(bytes: &[u8]) -> Result<Listen, Error> {
    decode(after_header(bytes)?, MAX_TO_SERVER)
}

pub fn encode_voice(voice: &Voice) -> Vec<u8> {
    encode(voice)
}

pub fn decode_voice(bytes: &[u8]) -> Result<Voice, Error> {
    let voice: Voice = decode(bytes, MAX_VOICE)?;
    let sane = |f: &Spoken| !f.sound.is_empty() && f.sound.len() <= MAX_SPOKEN;
    if voice.frames.len() <= SPOKEN_AT_ONCE && voice.frames.iter().all(sane) {
        Ok(voice)
    } else {
        Err(Error::Malformed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stuck_line_gets_no_more_and_silence_is_confirmed() {
        let now = Instant::now();
        let (mut near, mut far) = (Flow::new(now), Flow::new(now));
        let frame = Spoken { from: 0, number: 0, last: false, sound: [1].into() };
        assert_eq!(near.next(vec![], now), None);
        let mut lost = Vec::new();
        while near.is_free() {
            lost.push(near.next(vec![frame.clone()], now).unwrap());
        }
        assert_eq!(lost.len(), WINDOW as usize);
        let mut answers = 0;
        for bytes in lost {
            far.heard(&decode_voice(&bytes).unwrap());
            if let Some(bytes) = far.next(vec![], now) {
                near.heard(&decode_voice(&bytes).unwrap());
                answers += 1;
            }
        }
        assert!(near.is_free() && answers == WINDOW / CONFIRM);
        // Nonsense from the other side doesn't count.
        near.heard(&Voice { seen: 9000, ..Voice::default() });
        assert_eq!(near.confirmed, WINDOW);
        assert!(far.next(vec![], now).is_none() && far.next(vec![], now + IDLE).is_some());
    }

    #[test]
    fn voice_fits_and_strange_bytes_are_refused() {
        let frame = Spoken { from: 200, number: u16::MAX, last: true, sound: [7; MAX_SPOKEN].into() };
        let full = |n: usize| Voice { number: u16::MAX, seen: u16::MAX, frames: vec![frame.clone(); n] };
        let bytes = encode_voice(&full(SPOKEN_AT_ONCE));
        assert!(bytes.len() <= MAX_VOICE, "{}", bytes.len());
        assert_eq!(decode_voice(&bytes), Ok(full(SPOKEN_AT_ONCE)));
        assert!(decode_voice(&encode_voice(&full(SPOKEN_AT_ONCE + 1))).is_err());
        for sound in [vec![], vec![0; MAX_SPOKEN + 1]] {
            let bad = Voice { frames: vec![Spoken { sound: sound.into(), ..frame.clone() }], ..Voice::default() };
            assert!(decode_voice(&encode_voice(&bad)).is_err());
        }
        // An ordinary frame costs little more than its sound.
        let one = Voice { frames: vec![Spoken { sound: [1; 60].into(), ..frame.clone() }], ..full(0) };
        assert!(encode_voice(&one).len() <= 60 + 14);
        // Nothing that comes in can cause a panic.
        let mut noise = 1u32;
        for length in 0..3000 {
            let bytes: Vec<u8> = (0..length % 200)
                .map(|_| {
                    noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (noise >> 24) as u8
                })
                .collect();
            let _ = (decode_voice(&bytes), decode_listen(&bytes));
        }
        assert!(!format!("{:?}", full(1)).contains('7'));
        let listen = Listen { code: "ACDE3".into(), token: [9; 16] };
        assert_eq!(decode_listen(&encode_listen(&listen)), Ok(listen));
    }
}
