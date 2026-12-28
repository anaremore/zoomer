//! What the leaderboards sign: the layout of the week, how a player wants to be shown, and
//! who is sitting in a seat.
//!
//! All of it says who signed it, so it stays worth something when another server passes it on.

use crate::{Id, Identity, Purpose, Refused, digest_of, open};
use sim::{Mode, NO_TRAFFIC, Road, SPACINGS};
use std::io;

const DAY: u64 = 24 * 60 * 60;
const WEEK: u64 = 7 * DAY;
/// 1970 began on a Thursday, and weeks begin on Mondays, at midnight UTC.
const MONDAY: u64 = 3 * DAY;

/// The number of the week that this moment is in, counted from 1970.
pub fn week_of(seconds: u64) -> u32 {
    u32::try_from((seconds.saturating_add(MONDAY)) / WEEK).unwrap_or(u32::MAX)
}

/// When a week is over, in seconds since 1970.
pub fn end_of(week: u32) -> u64 {
    ((u64::from(week) + 1) * WEEK).saturating_sub(MONDAY)
}

/// The traffic that everybody meets in one week. The server makes it up when the week
/// begins, so nobody can practice on it before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Week {
    pub number: u32,
    pub root: [u8; 16],
}

impl Week {
    /// Every course, mode and amount of traffic has a layout of its own. Damage and weather
    /// share it.
    pub fn seed(&self, road: Road, mode: Mode, density: u8) -> u64 {
        // The putting course only knows golf without traffic, whatever else was chosen.
        let (mode, density) = if road == Road::PuttPalace { (Mode::Golf, NO_TRAFFIC) } else { (mode, density) };
        self.layout(road, mode, density)
    }

    fn layout(&self, road: Road, mode: Mode, density: u8) -> u64 {
        let race = u8::from(mode == Mode::Race);
        let hash = digest_of(&[b"zoomer layout\0", &self.root, &[road.index(), race, density]]);
        u64::from_le_bytes(hash[..8].try_into().expect("8 bytes"))
    }

    /// Runs of Cut Up are short, and always the same traffic would be learned by heart. So a week has this many,
    /// which is still far too few to look for a lucky one.
    pub const RUNS: u8 = 64;

    fn run(&self, number: u8) -> u64 {
        self.layout(Road::CutUp, Mode::Race, SPACINGS.len() as u8 + number)
    }

    /// The traffic of the run after this one. With any other seed, one of them to begin with.
    pub fn next_run(&self, seed: u64) -> u64 {
        let now = (0..Self::RUNS).find(|n| self.run(*n) == seed);
        self.run(now.map_or((seed % u64::from(Self::RUNS)) as u8, |n| (n + 1) % Self::RUNS))
    }

    /// Whether this is traffic of this week.
    pub fn has(&self, road: Road, mode: Mode, density: u8, seed: u64) -> bool {
        if road == Road::CutUp { (0..Self::RUNS).any(|n| self.run(n) == seed) } else { self.seed(road, mode, density) == seed }
    }

    /// By the server that made it up.
    pub fn sign(&self, server: &Identity) -> io::Result<Vec<u8>> {
        server.sign_whole(Purpose::Week, &[&self.number.to_le_bytes()[..], &self.root].concat())
    }

    /// Which server signed it, and what it says.
    pub fn open(data: &[u8]) -> Result<(Id, Self), Refused> {
        let (server, body) = open(Purpose::Week, data)?;
        let (number, root) = body.split_first_chunk().ok_or(Refused::Garbage)?;
        let root = root.try_into().map_err(|_| Refused::Garbage)?;
        Ok((server, Self { number: u32::from_le_bytes(*number), root }))
    }
}

/// How a player wants to be on the boards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shown {
    #[default]
    Name,
    /// Their results, but not whose they are.
    Hidden,
    /// Nothing at all.
    Off,
}

impl Shown {
    pub const ALL: [Self; 3] = [Self::Name, Self::Hidden, Self::Off];
}

/// Said by the player themselves. The newest one counts, whoever passes it on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    /// Seconds since 1970.
    pub at: u64,
    pub shown: Shown,
    pub name: String,
}

/// In bytes. Names are much shorter, but that is not for us to say.
const LONGEST_NAME: usize = 100;

impl Card {
    pub fn sign(&self, player: &Identity) -> io::Result<Vec<u8>> {
        let head = [&self.at.to_le_bytes()[..], &[self.shown as u8]].concat();
        player.sign_whole(Purpose::Card, &[&head, self.name.as_bytes()].concat())
    }

    pub fn open(data: &[u8]) -> Result<(Id, Self), Refused> {
        if data.len() > crate::PROOF + 9 + LONGEST_NAME {
            return Err(Refused::Garbage);
        }
        let (player, body) = open(Purpose::Card, data)?;
        let (at, rest) = body.split_first_chunk().ok_or(Refused::Garbage)?;
        let (&shown, name) = rest.split_first().ok_or(Refused::Garbage)?;
        let shown = *Shown::ALL.get(usize::from(shown)).ok_or(Refused::Garbage)?;
        let name = std::str::from_utf8(name).map_err(|_| Refused::Garbage)?.to_owned();
        Ok((player, Self { at: u64::from_le_bytes(*at), shown, name }))
    }
}

/// "I sit in this seat": what a player signs on entering a server. The challenge is made up
/// by the server for this once. The address is the one that the player connected to, so a
/// server can't pass the answer on to another and pose as the player there.
pub fn entry(challenge: &[u8; 32], token: &[u8; 16], address: &str) -> Vec<u8> {
    [&challenge[..], token, address.as_bytes()].concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PROOF, check};

    #[test]
    fn notes_and_cards_cannot_be_forged_or_mixed_up() {
        let (me, other) = (Identity::new().unwrap(), Identity::new().unwrap());
        let week = Week { number: 2973, root: [7; 16] };
        let note = week.sign(&me).unwrap();
        assert_eq!(Week::open(&note), Ok((me.id(), week)));
        let card = Card { at: 5, shown: Shown::Hidden, name: "Robin".into() };
        let signed = card.sign(&me).unwrap();
        assert_eq!(Card::open(&signed), Ok((me.id(), card)));
        // One is never taken for the other.
        assert!(Card::open(&note).is_err() && Week::open(&signed).is_err());
        for data in [&note, &signed] {
            for at in [0, 1, PROOF, data.len() - 1] {
                let mut bad = data.clone();
                bad[at] ^= 1;
                assert!(Week::open(&bad).is_err() && Card::open(&bad).is_err());
            }
            for length in 0..20 {
                assert!(Week::open(&data[..length]).is_err() && Card::open(&data[..PROOF + length.min(3)]).is_err());
            }
        }

        // An answer is good for one challenge, one seat and one server.
        let said = me.sign(Purpose::Enter, &entry(&[1; 32], &[2; 16], "a.example:443")).unwrap();
        let ok = |c: u8, t: u8, address: &str| check(Purpose::Enter, &said, &entry(&[c; 32], &[t; 16], address));
        assert_eq!(ok(1, 2, "a.example:443"), Ok(me.id()));
        assert!(ok(3, 2, "a.example:443").is_err() && ok(1, 3, "a.example:443").is_err() && ok(1, 2, "b.example:443").is_err());
        assert_ne!(me.id(), other.id());
    }
}
