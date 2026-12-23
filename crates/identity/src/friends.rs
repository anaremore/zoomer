//! What friends say to each other: the code that finds somebody, and the signed letters
//! with which one asks and the other says yes.
//!
//! A server passes letters on, but it can't write any. Neither side counts the other as a
//! friend without a letter by that very key, and a "yes" repeats the number of the question,
//! so an old one is no answer to a new question.

use crate::{Id, Identity, PROOF, Purpose, Refused, digest_of, open};
use std::{fmt, io};

/// Leads to one player: the first half of their ID. It takes 2^128 tries to make another key
/// with the code of somebody else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Code(pub [u8; 16]);

/// Without letters that look like others. Those are read as what they look like.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// 128 bits of the ID and 12 to notice typos.
const LENGTH: usize = 28;

impl Id {
    pub fn code(&self) -> Code {
        let (half, _) = self.0.split_first_chunk().expect("an ID is longer");
        Code(*half)
    }
}

impl Code {
    fn check(&self) -> u32 {
        let hash = digest_of(&[b"zoomer friend code\0", &self.0]);
        u32::from(u16::from_le_bytes([hash[0], hash[1]]) & 0xfff)
    }

    /// Enough of it to tell people with the same name apart, as `Id::tag`.
    pub fn tag(&self) -> [u8; 4] {
        [self.0[0], self.0[1], self.0[2], self.0[3]]
    }

    /// As it was typed or pasted. None if there is a mistake in it.
    pub fn read(text: &str) -> Option<Self> {
        let (mut bytes, mut check) = ([0; 16], 0);
        let mut count = 0;
        for c in text.chars().take(200).filter(|c| !c.is_whitespace() && *c != '-') {
            let c = match c.to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                c => c,
            };
            let value = LETTERS.iter().position(|l| char::from(*l) == c)? as u32;
            for bit in 0..5 {
                let (at, on) = (count * 5 + bit, value >> (4 - bit) & 1);
                match at {
                    0..128 => bytes[at / 8] |= (on as u8) << (7 - at % 8),
                    _ => check = check << 1 | on,
                }
            }
            count += 1;
            if count > LENGTH {
                return None;
            }
        }
        let code = Self(bytes);
        (count == LENGTH && check == code.check()).then_some(code)
    }
}

/// Seven groups of four.
impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let check = self.check();
        let bit = |at: usize| match at {
            0..128 => u32::from(self.0[at / 8] >> (7 - at % 8) & 1),
            _ => check >> (139 - at) & 1,
        };
        for i in 0..LENGTH {
            if i > 0 && i % 4 == 0 {
                f.write_str("-")?;
            }
            let value = (0..5).fold(0, |all, b| all << 1 | bit(i * 5 + b));
            write!(f, "{}", char::from(LETTERS[value as usize]))?;
        }
        Ok(())
    }
}

/// "I want to be friends with you", or "yes".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Letter {
    /// Whom it is for. Nobody else can do anything with it.
    pub to: Code,
    /// Made up for every question. A yes repeats it.
    pub number: [u8; 16],
    pub yes: bool,
    /// Seconds since 1970.
    pub at: u64,
    /// What they call themselves.
    pub name: String,
}

/// In bytes. Names are much shorter, but that is not for us to say.
const LONGEST_NAME: usize = 100;
/// The largest letter, signature and all.
pub const MAX_LETTER: usize = PROOF + 41 + LONGEST_NAME;

impl Letter {
    pub fn sign(&self, player: &Identity) -> io::Result<Vec<u8>> {
        let body = [&self.to.0[..], &self.number, &[u8::from(self.yes)], &self.at.to_le_bytes(), self.name.as_bytes()].concat();
        player.sign_whole(Purpose::Friend, &body)
    }

    /// Who wrote it, and what.
    pub fn open(data: &[u8]) -> Result<(Id, Self), Refused> {
        if data.len() > MAX_LETTER {
            return Err(Refused::Garbage);
        }
        let (player, body) = open(Purpose::Friend, data)?;
        let parts = || {
            let (to, rest) = body.split_first_chunk()?;
            let (number, rest) = rest.split_first_chunk()?;
            let (yes, rest) = rest.split_first()?;
            let (at, name) = rest.split_first_chunk()?;
            let name = std::str::from_utf8(name).ok()?.to_owned();
            (*yes < 2).then_some(Self { to: Code(*to), number: *number, yes: *yes == 1, at: u64::from_le_bytes(*at), name })
        };
        Ok((player, parts().ok_or(Refused::Garbage)?))
    }
}

/// What two friends know and nobody else, except the server that carried their letters. Each
/// can show it to be told of the other, and it doesn't say who they are.
pub fn tie(a: Code, b: Code, number: &[u8; 16]) -> [u8; 16] {
    let hash = digest_of(&[b"zoomer tie\0", number, &a.min(b).0, &a.max(b).0]);
    *hash.first_chunk().expect("a hash is longer")
}

/// Somebody a player has blocked, for the server they play on. It can only tell who that is when it
/// meets them, and the same one looks different from every seat. `seat` is the token of the player.
pub fn shade(seat: &[u8], who: Code) -> [u8; 8] {
    let hash = digest_of(&[b"zoomer shade\0", seat, &who.0]);
    *hash.first_chunk().expect("a hash is longer")
}

/// "This is me, at your door": what a player signs to hear from their friends. As with
/// `boards::entry`, it is good for one challenge and one server.
pub fn greeting(challenge: &[u8; 32], address: &str) -> Vec<u8> {
    [&challenge[..], address.as_bytes()].concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{boards::entry, check};

    #[test]
    fn a_code_leads_to_one_player_and_typos_are_noticed() {
        let me = Identity::new().unwrap().id();
        let text = me.code().to_string();
        assert_eq!(text.len(), 34);
        assert_eq!(Code::read(&text), Some(me.code()));
        assert_eq!(Code::read(&format!("  {} \n", text.to_lowercase().replace('-', " ").replace('0', "o").replace('1', "l"))), Some(me.code()));
        let mut unnoticed = 0;
        for at in (0..text.len()).filter(|at| text.as_bytes()[*at] != b'-') {
            for new in LETTERS.iter().filter(|l| **l != text.as_bytes()[at]) {
                let mut wrong = text.clone().into_bytes();
                wrong[at] = *new;
                unnoticed += u32::from(Code::read(std::str::from_utf8(&wrong).unwrap()).is_some());
            }
        }
        // One in 4096, of 868.
        assert!(unnoticed < 8, "{unnoticed}");
        for bad in ["", "ACDE", &text[1..], &format!("{text}0"), &"é".repeat(28)] {
            assert_eq!(Code::read(bad), None, "{bad}");
        }
    }

    #[test]
    fn letters_and_greetings_cannot_be_forged_or_used_for_anything_else() {
        let (me, you) = (Identity::new().unwrap(), Identity::new().unwrap());
        let letter = Letter { to: you.id().code(), number: [3; 16], yes: true, at: 7, name: "Robin".into() };
        let signed = letter.sign(&me).unwrap();
        assert_eq!(Letter::open(&signed), Ok((me.id(), letter)));
        // Whoever it is for, the question, the answer, the time and the name: nothing can be changed.
        for at in [1, PROOF - 1, PROOF, PROOF + 16, PROOF + 32, PROOF + 33, signed.len() - 1] {
            let mut bad = signed.clone();
            bad[at] ^= 1;
            assert!(Letter::open(&bad).is_err(), "{at}");
        }
        for length in [0, PROOF, PROOF + 40, signed.len() - 1] {
            assert!(Letter::open(&signed[..length]).is_err());
        }

        // A greeting is good for one challenge, one server and one door.
        let (challenge, here) = ([1; 32], "a.example:443");
        let proof = me.sign(Purpose::Meet, &greeting(&challenge, here)).unwrap();
        assert_eq!(check(Purpose::Meet, &proof, &greeting(&challenge, here)), Ok(me.id()));
        assert!(check(Purpose::Meet, &proof, &greeting(&[2; 32], here)).is_err());
        assert!(check(Purpose::Meet, &proof, &greeting(&challenge, "b.example:443")).is_err());
        assert!(check(Purpose::Enter, &proof, &greeting(&challenge, here)).is_err());
        let seat = me.sign(Purpose::Enter, &entry(&challenge, &[0; 16], here)).unwrap();
        assert!(check(Purpose::Meet, &seat, &entry(&challenge, &[0; 16], here)).is_err());
    }
}
