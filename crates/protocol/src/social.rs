//! Typed chat, and who hears whom.

use serde::{Deserialize, Serialize};

/// Longest typed line, in characters.
pub const MAX_SAY: usize = 120;

/// What can be said with one button. Only the number goes over the wire.
pub const PHRASES: [&str; 6] =
    ["Nice shot!", "Sorry!", "Watch this!", "Out of my way!", "Wait for me!", "Ha ha!"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Say {
    Text(String),
    /// An index into `PHRASES`.
    Phrase(u8),
}

impl Say {
    /// What is fit to pass on, or None if nothing is left of it.
    pub fn clean(self) -> Option<Say> {
        match self {
            Say::Text(text) => clean_say(&text).map(Say::Text),
            Say::Phrase(i) => PHRASES.get(i as usize).map(|_| Say::Phrase(i)),
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Say::Text(text) => text,
            Say::Phrase(i) => PHRASES.get(*i as usize).copied().unwrap_or(""),
        }
    }
}

/// Gestures that everybody has, and all dances there are, whoever owns them.
pub const GESTURES: u8 = 8;
pub const DANCES: u8 = 19;
/// What some cars can show off with. There is room for more than there are, and a game shows nothing for one it doesn't know.
pub const CAR_TRICKS: u8 = 32;

/// Two horns on the roof: while they are on, a voice reaches much further, in meters. They go off by themselves, in seconds.
pub const LOUDSPEAKER: Emote = Emote::Car(7);
pub const LOUD: f32 = 900.0;
pub const LOUD_LASTS: u32 = 60;

/// What somebody shows with their body. It changes nothing in the round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Emote {
    Gesture(u8),
    /// As they are numbered in a look.
    Dance(u8),
    /// Something that their car does.
    Car(u8),
}

impl Emote {
    /// There is one of that number.
    pub fn is_known(self) -> bool {
        match self {
            Emote::Gesture(i) => i < GESTURES,
            Emote::Dance(i) => i < DANCES,
            Emote::Car(i) => i < CAR_TRICKS,
        }
    }
}

/// What somebody is reported for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    Hate,
    Insults,
    Threats,
    Cheating,
    /// Whatever else keeps others from playing.
    Spoiling,
}

impl Why {
    pub const ALL: [Why; 5] = [Why::Hate, Why::Insults, Why::Threats, Why::Cheating, Why::Spoiling];

    pub fn name(self) -> &'static str {
        ["Hate", "Insults", "Threats", "Cheating", "Spoiling the game"][self as usize]
    }
}

/// Something that was said. The server puts all lines of a room in one order,
/// which is the same for everyone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// Counts up within a room, so nobody shows a line twice.
    pub number: u32,
    pub from: u8,
    /// The speaker may be gone by the time somebody reads this.
    pub name: String,
    pub color: u8,
    pub say: Say,
}

impl Line {
    /// Safe to put on the screen.
    pub fn is_sane(&self) -> bool {
        self.color < crate::COLORS
            && self.name == crate::clean_name(&self.name)
            && self.say.clone().clean().as_ref() == Some(&self.say)
    }
}

/// Who hears whom during a match. Outside it everyone hears everyone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hear {
    /// Everyone. Those who are near are heard from where they are, the others over the radio.
    #[default]
    Natural,
    /// Everyone, clear and equally loud wherever they are, as in the lobby.
    All,
    /// Louder as cars get closer. Those who only watch talk among themselves.
    Nearby,
    Off,
}

/// Invisible characters, and those that turn text around or have no meaning here.
fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
            | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{e000}'..='\u{f8ff}'
            | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}'
            | '\u{e0000}'..)
}

/// Marks that go on top of the letter before them.
fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}' | '\u{483}'..='\u{489}' | '\u{1ab0}'..='\u{1aff}'
        | '\u{1dc0}'..='\u{1dff}' | '\u{20d0}'..='\u{20ff}' | '\u{fe20}'..='\u{fe2f}')
}

/// One tidy line of text, or None if there is nothing to read in it.
pub fn clean_say(text: &str) -> Option<String> {
    let mut clean = String::new();
    let (mut length, mut marks) = (0, 0);
    for c in text.chars().take(1000) {
        let c = if c.is_whitespace() { ' ' } else { c };
        // Two marks are enough for any language. More of them climb over other lines.
        marks = if is_mark(c) { marks + 1 } else { 0 };
        let doubled = c == ' ' && (clean.is_empty() || clean.ends_with(' '));
        if is_hidden(c) || doubled || marks > 2 || (marks > 0 && clean.is_empty()) {
            continue;
        }
        if length == MAX_SAY {
            break;
        }
        clean.push(c);
        length += 1;
    }
    clean.truncate(clean.trim_end().len());
    (!clean.is_empty()).then_some(clean)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_people_say_is_cleaned() {
        let is = |dirty: &str, clean: &str| assert_eq!(clean_say(dirty).as_deref(), Some(clean));
        is("  hello \n\t there\u{7}! ", "hello there!");
        is("\u{202e}evil\u{200b}\u{feff}", "evil");
        is("Zoë: ça va? 你好 🙂", "Zoë: ça va? 你好 🙂");
        is("e\u{301}\u{301}\u{301}\u{301}\u{301}x", "e\u{301}\u{301}x");
        for nothing in ["", "   ", "\u{0}\u{1b}", "\u{301}\u{301}", "\u{2028}\u{3164}"] {
            assert_eq!(clean_say(nothing), None, "{nothing:?}");
        }
        let long = clean_say(&"ab ".repeat(5000)).unwrap();
        assert!(long.chars().count() <= MAX_SAY);
        // Cleaning twice changes nothing, which is how the game checks the server.
        for text in ["a \u{202e} b", "x\u{301} \u{301}", &"a b".repeat(60), "\u{301}a", "a\u{200b}\u{301}\u{301}\u{301}"] {
            if let Some(once) = clean_say(text) {
                assert_eq!(clean_say(&once), Some(once.clone()), "{text:?}");
            }
        }
        assert_eq!(Say::Phrase(PHRASES.len() as u8).clean(), None);
    }
}
