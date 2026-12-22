//! Who is here, and what their friends hear of it. No sockets and no clock.
//!
//! Everything somebody is told about a friend comes from `sight`. If a friend is away, hides,
//! doesn't have them as a friend any more or has blocked them, it returns the same: nothing.

use std::{
    cell::Cell,
    collections::HashMap,
    net::IpAddr,
    time::{Duration, Instant},
};

use protocol::{At, INVITED_FOR, Invitation, Spot, Tie, Token, Who, Word};
use tokio::sync::mpsc::Sender;

use super::letters::{Change, Kept, Letters};
use crate::limits::Bucket;

/// Invitations: how many at once, and how many in a second after that.
const INVITES: (f64, f64) = (6.0, 0.2);

struct Guest {
    /// Tells an old connection of the same player from the new one.
    visit: u64,
    name: String,
    hidden: bool,
    ties: Vec<Tie>,
    at: At,
    spot: Spot,
    hosts: bool,
    /// What they were told last of each friend who is here.
    told: HashMap<Tie, Word>,
    out: Sender<Word>,
    /// Too slow to listen. They missed something, so they have to start again.
    late: Cell<bool>,
    invites: Bucket,
}

impl Guest {
    fn tell(&self, word: Word) {
        if self.out.try_send(word).is_err() {
            self.late.set(true);
        }
    }
}

/// An invitation on its way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub number: u32,
    from: Who,
    to: Who,
    pub code: String,
    /// The seat of whoever sent it.
    pub seat: Token,
    until: Instant,
}

pub struct Hub {
    guests: HashMap<Who, Guest>,
    /// Who has shown each tie. More than two can't know it.
    ties: HashMap<Tie, Vec<Who>>,
    open: Vec<Open>,
    visits: u64,
    pub letters: Letters,
}

impl Hub {
    pub fn new(now: Instant) -> Self {
        Self { guests: HashMap::new(), ties: HashMap::new(), open: Vec::new(), visits: 0, letters: Letters::new(now) }
    }

    /// Somebody has proven who they are. Returns the number of this visit.
    pub fn arrive(&mut self, who: Who, out: Sender<Word>, now: Instant) -> u64 {
        if let Some(old) = self.guests.get(&who) {
            old.tell(Word::Elsewhere);
            self.leave(who, old.visit);
        }
        self.visits += 1;
        let guest = Guest {
            visit: self.visits,
            name: String::new(),
            hidden: true,
            ties: Vec::new(),
            at: At::Menu,
            spot: Spot::Menu,
            hosts: false,
            told: HashMap::new(),
            out,
            late: Cell::new(false),
            invites: Bucket::new(INVITES.1, INVITES.0, now),
        };
        for letter in self.letters.for_reader(who) {
            guest.tell(Word::Letter(letter.signed.clone()));
        }
        self.guests.insert(who, guest);
        self.visits
    }

    /// The letters from the file, a moment after the server has started. Everyone who was
    /// here before comes back at once, so some readers are quicker than the file.
    pub fn load(&mut self, kept: Vec<Kept>) {
        for letter in self.letters.load(kept) {
            self.tell(letter.reader, Word::Letter(letter.signed));
        }
    }

    pub fn leave(&mut self, who: Who, visit: u64) {
        if self.guests.get(&who).is_none_or(|g| g.visit != visit) {
            return;
        }
        let ties = self.guests.remove(&who).map(|g| g.ties).unwrap_or_default();
        for tie in ties {
            self.untie(who, tie);
        }
    }

    /// Whether this visit still counts, and nothing was missed in it.
    pub fn is_here(&self, who: Who, visit: u64) -> bool {
        self.guests.get(&who).is_some_and(|g| g.visit == visit && !g.late.get())
    }

    fn untie(&mut self, who: Who, tie: Tie) {
        if let Some(both) = self.ties.get_mut(&tie) {
            both.retain(|w| *w != who);
            if both.is_empty() {
                self.ties.remove(&tie);
            }
        }
        self.look(tie);
    }

    fn other(&self, who: Who, tie: Tie) -> Option<(Who, &Guest)> {
        let both = self.ties.get(&tie)?;
        let other = both.iter().find(|w| **w != who).filter(|_| both.contains(&who))?;
        Some((*other, self.guests.get(other)?))
    }

    /// What this player may know about the friend behind a tie right now.
    fn sight(&self, who: Who, tie: Tie) -> Option<Word> {
        let (friend, guest) = self.other(who, tie).filter(|(_, g)| !g.hidden)?;
        Some(Word::Here { tie, who: friend, name: guest.name.clone(), place: guest.spot.clone() })
    }

    /// Tells both sides of a tie what has changed for them.
    fn look(&mut self, tie: Tie) {
        for who in self.ties.get(&tie).cloned().unwrap_or_default() {
            let now = self.sight(who, tie);
            let Some(guest) = self.guests.get_mut(&who) else { continue };
            if guest.told.get(&tie) == now.as_ref() {
                continue;
            }
            match now {
                Some(word) => {
                    guest.told.insert(tie, word.clone());
                    guest.tell(word);
                }
                None => {
                    guest.told.remove(&tie);
                    guest.tell(Word::Gone(tie));
                }
            }
        }
    }

    pub fn ties(&mut self, who: Who, name: String, hidden: bool, mut ties: Vec<Tie>) {
        ties.sort_unstable();
        ties.dedup();
        let Some(guest) = self.guests.get_mut(&who) else { return };
        (guest.name, guest.hidden) = (name, hidden);
        let old = std::mem::replace(&mut guest.ties, ties.clone());
        for gone in old.into_iter().filter(|t| ties.binary_search(t).is_err()) {
            self.untie(who, gone);
            if let Some(guest) = self.guests.get_mut(&who)
                && guest.told.remove(&gone).is_some()
            {
                guest.tell(Word::Gone(gone));
            }
        }
        for tie in ties {
            let both = self.ties.entry(tie).or_default();
            if !both.contains(&who) && both.len() < 2 {
                both.push(who);
            }
            self.look(tie);
        }
    }

    pub fn at(&mut self, who: Who, at: At) {
        let Some(guest) = self.guests.get_mut(&who) else { return };
        guest.at = at.clone();
        let spot = match &at {
            At::Menu => Spot::Menu,
            At::Alone => Spot::Alone,
            // For whoever knows the rooms to say.
            At::Seat { .. } => return,
        };
        self.place(who, &at, spot, false);
    }

    /// Everyone in a room, for whoever knows the rooms.
    pub fn seated(&self) -> Vec<(Who, String, Token)> {
        let seat = |(who, g): (&Who, &Guest)| match &g.at {
            At::Seat { code, token } => Some((*who, code.clone(), *token)),
            _ => None,
        };
        self.guests.iter().filter_map(seat).collect()
    }

    /// What is to be seen where this player said they are, unless they have moved on.
    pub fn place(&mut self, who: Who, at: &At, spot: Spot, hosts: bool) {
        let Some(guest) = self.guests.get_mut(&who).filter(|g| g.at == *at) else { return };
        guest.hosts = hosts;
        if guest.spot != spot {
            guest.spot = spot;
            for tie in guest.ties.clone() {
                self.look(tie);
            }
        }
    }

    /// A letter whose signature is fine, by somebody who is here. False if they send too
    /// many. Nothing else is ever said about it.
    pub fn post(&mut self, letter: Kept, from: IpAddr, now: Instant) -> (bool, Vec<Change>) {
        if !self.letters.admits(letter.writer, from, now) {
            return (false, Vec::new());
        }
        if let Some(reader) = self.guests.get(&letter.reader) {
            reader.tell(Word::Letter(letter.signed.clone()));
        }
        (true, self.letters.keep(letter))
    }

    /// Invites a friend to the lobby this player is in.
    pub fn invite(&mut self, who: Who, tie: Tie, now: Instant) {
        let sent = self.try_invite(who, tie, now).is_some();
        if let Some(guest) = self.guests.get(&who) {
            guest.tell(Word::Asked { tie, sent });
        }
    }

    fn try_invite(&mut self, who: Who, tie: Tie, now: Instant) -> Option<()> {
        let guest = self.guests.get_mut(&who)?;
        let (At::Seat { code, token }, Spot::Room { name, locked, .. }) = (&guest.at, &guest.spot) else { return None };
        if guest.hidden || !guest.invites.take(now) {
            return None;
        }
        let (code, seat, lobby, locked) = (code.clone(), *token, name.clone(), *locked && !guest.hosts);
        let (to, _) = self.other(who, tie).filter(|(_, g)| !g.hidden)?;
        let mut number = [0; 4];
        getrandom::fill(&mut number).ok()?;
        let number = u32::from_le_bytes(number);
        self.open.retain(|o| o.until > now && o.number != number && (o.from, o.to) != (who, to));
        self.open.push(Open { number, from: who, to, code, seat, until: now + Duration::from_secs(INVITED_FOR) });
        self.guests.get(&to)?.tell(Word::Invited(Invitation { number, from: tie, lobby, locked }));
        Some(())
    }

    /// An invitation of this player that can still be taken.
    pub fn invitation(&self, number: u32, to: Who, now: Instant) -> Option<Open> {
        self.open.iter().find(|o| o.number == number && o.to == to && o.until > now).cloned()
    }

    pub fn used(&mut self, number: u32) {
        self.open.retain(|o| o.number != number);
    }

    pub fn tell(&self, who: Who, word: Word) {
        if let Some(guest) = self.guests.get(&who) {
            guest.tell(word);
        }
    }
}
