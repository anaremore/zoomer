//! The list of friends, which belongs to the player: a small text file beside the settings.
//!
//! Nobody gets into it as a friend without two letters: a question by one side and a yes by
//! the other. The rules are all here, without a connection or a screen.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

use identity::friends::{Code, Letter};
use protocol::{MAX_FRIENDS, clean_name};

/// Open questions, those of others, and everyone in the file.
const MOST_ASKED: usize = 20;
const MOST_REQUESTS: usize = 50;
const MOST_IN_ALL: usize = 1000;
/// Seconds for which a no is remembered. Until then whoever asks again isn't heard.
const NO_LASTS: u64 = 30 * 24 * 60 * 60;
/// A letter that is older has been kept by somebody who shouldn't have.
const LETTER_LASTS: u64 = 40 * 24 * 60 * 60;
const TITLE: &str = "# Zoomer friends 1";

/// Of a question.
pub type Number = [u8; 16];

/// How somebody and the player stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bond {
    /// Both said yes, to these questions. Two of them if both asked at the same time: then
    /// neither can know which one the other got to see.
    Friend { numbers: Vec<Number>, /** They may not have our yes to this one yet. */ owe: Option<Number> },
    /// The player asked and has no answer yet.
    Asked(Number),
    /// They asked, and the player hasn't decided.
    Wants(Number),
    /// The player said no, then. They only know that there is no answer yet.
    Declined(u64),
    Blocked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    /// What they called themselves last. Only a label.
    pub name: String,
    pub bond: Bond,
}

/// What a letter changed, for the player to hear of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    Wants,
    Friends,
}

#[derive(Default)]
pub struct Book {
    pub people: BTreeMap<Code, Person>,
    /// Missing if there is no place to keep it, or if there is a file that can't be read.
    path: Option<PathBuf>,
    changed: bool,
    /// Another one after every change.
    pub version: u32,
}

fn made_up() -> Number {
    let mut number = [0; 16];
    // Without it the question could be guessed, so there is none.
    getrandom::fill(&mut number).expect("the system has random numbers");
    number
}

impl Book {
    pub fn open(folder: &Path) -> Self {
        let path = folder.join("friends.txt");
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Self { path: Some(path), ..Self::default() },
            Err(e) => {
                eprintln!("Could not read the list of friends, so it stays as it is: {e}");
                return Self::default();
            }
        };
        let (people, whole) = read(&String::from_utf8_lossy(&bytes));
        let mut book = Self { people, path: Some(path.clone()), ..Self::default() };
        // Damaged, or by a newer version. What is in it is kept aside before anything is written.
        if !whole {
            let mut copies = (1..1000).map(|n| folder.join(format!("friends-damaged-{n}.txt")));
            let copied = copies.find(|c| !c.exists() || fs::read(c).is_ok_and(|old| old == bytes)).map(|c| fs::write(c, &bytes));
            if !matches!(copied, Some(Ok(()))) {
                eprintln!("The list of friends is damaged and could not be copied, so it stays as it is");
                book.path = None;
            }
        }
        book
    }

    /// Writes it if something changed: a new file first, which then takes the place of the old.
    pub fn save(&mut self) {
        if !std::mem::take(&mut self.changed) {
            return;
        }
        let Some(path) = &self.path else { return };
        let fresh = path.with_extension(format!("{}.tmp", std::process::id()));
        let done = (|| {
            let mut file = fs::File::create(&fresh)?;
            io::Write::write_all(&mut file, self.to_text().as_bytes())?;
            file.sync_all()?;
            drop(file);
            fs::rename(&fresh, path)
        })();
        if let Err(e) = done {
            eprintln!("Could not save the list of friends: {e}");
            let _ = fs::remove_file(fresh);
        }
    }

    fn to_text(&self) -> String {
        let mut text = format!("{TITLE}\n");
        for (code, Person { name, bond }) in &self.people {
            let word = match bond {
                Bond::Friend { numbers, owe } => {
                    let numbers: Vec<String> = numbers.iter().map(hex).collect();
                    format!("friend {} {}", numbers.join(","), owe.as_ref().map_or("-".into(), hex))
                }
                Bond::Asked(n) => format!("asked {}", hex(n)),
                Bond::Wants(n) => format!("wants {}", hex(n)),
                Bond::Declined(at) => format!("declined {at}"),
                Bond::Blocked => "blocked".into(),
            };
            text += &format!("{code} {word} {name}\n");
        }
        text
    }

    pub fn bond(&self, code: Code) -> Option<&Bond> {
        self.people.get(&code).map(|p| &p.bond)
    }

    pub fn is_friend(&self, code: Code) -> bool {
        matches!(self.bond(code), Some(Bond::Friend { .. }))
    }

    pub fn is_blocked(&self, code: Code) -> bool {
        self.bond(code) == Some(&Bond::Blocked)
    }

    fn count(&self, what: fn(&Bond) -> bool) -> usize {
        self.people.values().filter(|p| what(&p.bond)).count()
    }

    fn put(&mut self, code: Code, name: &str, bond: Bond) {
        // Until they write, nobody knows what somebody behind a code is called.
        let name = match self.people.get(&code) {
            old if name.is_empty() => old.map_or(String::new(), |p| p.name.clone()),
            _ => clean_name(name),
        };
        self.people.insert(code, Person { name, bond });
        self.change();
    }

    fn drop(&mut self, code: Code) {
        if self.people.remove(&code).is_some() {
            self.change();
        }
    }

    fn change(&mut self) {
        self.changed = true;
        self.version = self.version.wrapping_add(1);
    }

    /// Somebody new may come in.
    fn room(&self) -> Result<(), &'static str> {
        if self.count(|b| matches!(b, Bond::Friend { .. })) >= MAX_FRIENDS {
            return Err("Your list of friends is full.");
        }
        if self.people.len() >= MOST_IN_ALL {
            return Err("Your list is full. Take somebody off it first.");
        }
        Ok(())
    }

    // ------------------------------------------------------ What the player does

    /// Asks somebody, or says yes if they asked first.
    pub fn ask(&mut self, code: Code, name: &str) -> Result<(), &'static str> {
        match self.bond(code) {
            Some(Bond::Friend { .. }) => Err("You are friends already."),
            Some(Bond::Asked(_)) => Err("You asked them already. There is no answer yet."),
            Some(Bond::Blocked) => Err("You blocked this player. Undo that first."),
            Some(Bond::Wants(_)) => self.say_yes(code),
            Some(Bond::Declined(_)) | None => {
                self.room()?;
                if self.count(|b| matches!(b, Bond::Asked(_))) >= MOST_ASKED {
                    return Err("Too many of your questions have no answer yet. Take one back first.");
                }
                self.put(code, name, Bond::Asked(made_up()));
                Ok(())
            }
        }
    }

    pub fn say_yes(&mut self, code: Code) -> Result<(), &'static str> {
        let Some(&Bond::Wants(number)) = self.bond(code) else { return Err("They took their question back.") };
        self.room()?;
        self.put(code, "", Bond::Friend { numbers: vec![number], owe: Some(number) });
        Ok(())
    }

    pub fn say_no(&mut self, code: Code, now: u64) {
        if let Some(Bond::Wants(_)) = self.bond(code) {
            self.put(code, "", Bond::Declined(now));
        }
    }

    /// Takes back a question, or a friendship. The other side isn't told.
    pub fn remove(&mut self, code: Code) {
        if let Some(Bond::Friend { .. } | Bond::Asked(_)) = self.bond(code) {
            self.drop(code);
        }
    }

    pub fn block(&mut self, code: Code, name: &str) {
        self.put(code, name, Bond::Blocked);
    }

    pub fn unblock(&mut self, code: Code) {
        if self.is_blocked(code) {
            self.drop(code);
        }
    }

    // ------------------------------------------------------ What the others do

    /// A letter to the player by whoever has this code. Its signature is fine.
    pub fn hear(&mut self, from: Code, letter: &Letter, now: u64) -> Outcome {
        if letter.at.saturating_add(LETTER_LASTS) < now {
            return Outcome::Nothing;
        }
        let (number, name) = (letter.number, &*letter.name);
        match self.bond(from).cloned() {
            Some(Bond::Blocked) => Outcome::Nothing,
            // A yes is only worth something to whoever asked just that.
            Some(Bond::Asked(mine)) if letter.yes => {
                if number != mine {
                    return Outcome::Nothing;
                }
                self.put(from, name, Bond::Friend { numbers: vec![number], owe: None });
                Outcome::Friends
            }
            _ if letter.yes => Outcome::Nothing,
            // Both asked, so both want it.
            Some(Bond::Asked(mine)) => {
                self.put(from, name, Bond::Friend { numbers: vec![number, mine], owe: Some(number) });
                Outcome::Friends
            }
            // Our yes didn't arrive, or they lost their list.
            Some(Bond::Friend { mut numbers, .. }) => {
                if !numbers.contains(&number) {
                    numbers.insert(0, number);
                    numbers.truncate(2);
                }
                self.put(from, name, Bond::Friend { numbers, owe: Some(number) });
                Outcome::Nothing
            }
            Some(Bond::Declined(at)) if at.saturating_add(NO_LASTS) > now => Outcome::Nothing,
            Some(Bond::Wants(old)) => {
                if old != number {
                    self.put(from, name, Bond::Wants(number));
                }
                Outcome::Nothing
            }
            Some(Bond::Declined(_)) | None => {
                if self.count(|b| matches!(b, Bond::Wants(_))) >= MOST_REQUESTS || self.people.len() >= MOST_IN_ALL {
                    return Outcome::Nothing;
                }
                self.put(from, name, Bond::Wants(number));
                Outcome::Wants
            }
        }
    }

    /// The server showed us this friend, so they have us as a friend too.
    pub fn met(&mut self, code: Code, name: &str) {
        let Some(person) = self.people.get_mut(&code) else { return };
        if let Bond::Friend { owe, .. } = &mut person.bond {
            self.changed |= owe.take().is_some() || person.name != name;
            person.name = name.into();
        }
    }

    /// What has to reach others: to whom, about which question, and whether it is a yes.
    pub fn letters(&self) -> Vec<(Code, Number, bool)> {
        let one = |(code, p): (&Code, &Person)| match &p.bond {
            Bond::Asked(n) => Some((*code, *n, false)),
            Bond::Friend { owe: Some(n), .. } => Some((*code, *n, true)),
            _ => None,
        };
        self.people.iter().filter_map(one).collect()
    }
}

fn hex(number: &Number) -> String {
    number.iter().map(|b| format!("{b:02x}")).collect()
}

fn number(text: &str) -> Option<Number> {
    let mut number = [0; 16];
    if text.len() != 32 || !text.is_ascii() {
        return None;
    }
    for (i, byte) in number.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(number)
}

/// Everything that makes sense in a file, and whether that was all of it.
fn read(text: &str) -> (BTreeMap<Code, Person>, bool) {
    let mut lines = text.lines();
    let mut whole = lines.next().is_some_and(|l| l.trim_end() == TITLE);
    let mut people = BTreeMap::new();
    for line in lines.filter(|l| !l.trim().is_empty()) {
        match person(line) {
            Some((code, person)) if people.len() < MOST_IN_ALL => drop(people.insert(code, person)),
            _ => whole = false,
        }
    }
    (people, whole)
}

fn person(line: &str) -> Option<(Code, Person)> {
    let (code, rest) = line.split_once(' ')?;
    let code = Code::read(code)?;
    let (word, rest) = rest.split_once(' ')?;
    let (bond, name) = match word {
        "friend" => {
            let (numbers, rest) = rest.split_once(' ')?;
            let (owe, name) = rest.split_once(' ')?;
            let numbers: Vec<Number> = numbers.split(',').map(number).collect::<Option<_>>()?;
            let owe = if owe == "-" { None } else { Some(number(owe)?) };
            ((1..=2).contains(&numbers.len()).then_some(Bond::Friend { numbers, owe })?, name)
        }
        "asked" | "wants" => {
            let (n, name) = rest.split_once(' ')?;
            (if word == "asked" { Bond::Asked(number(n)?) } else { Bond::Wants(number(n)?) }, name)
        }
        "declined" => {
            let (at, name) = rest.split_once(' ')?;
            (Bond::Declined(at.parse().ok()?), name)
        }
        "blocked" => (Bond::Blocked, rest),
        _ => return None,
    };
    Some((code, Person { name: if name.is_empty() { String::new() } else { clean_name(name) }, bond }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: Code = Code([1; 16]);
    const YOU: Code = Code([2; 16]);
    const NOW: u64 = 1_800_000_000;

    /// What one side would send to the other right now.
    fn sent(from: &Book, to: Code) -> Vec<Letter> {
        let letters = from.letters().into_iter().filter(|l| l.0 == to);
        letters.map(|(to, number, yes)| Letter { to, number, yes, at: NOW, name: "Robin".into() }).collect()
    }

    fn numbers(book: &Book, of: Code) -> Vec<Number> {
        match book.bond(of) {
            Some(Bond::Friend { numbers, .. }) => numbers.clone(),
            _ => vec![],
        }
    }

    #[test]
    fn nobody_is_a_friend_until_both_said_yes() {
        let (mut me, mut you) = (Book::default(), Book::default());
        me.ask(YOU, "").unwrap();
        let question = sent(&me, YOU).remove(0);
        assert_eq!(you.hear(ME, &question, NOW), Outcome::Wants);
        assert!(!me.is_friend(YOU) && !you.is_friend(ME));

        // A yes to something else, and an old one, are no answer.
        let other = Letter { number: [9; 16], yes: true, ..question.clone() };
        assert_eq!(me.hear(YOU, &other, NOW), Outcome::Nothing);
        let old = Letter { yes: true, at: NOW - LETTER_LASTS - 1, ..question.clone() };
        assert_eq!(me.hear(YOU, &old, NOW), Outcome::Nothing);
        assert!(!me.is_friend(YOU));

        // Nor is one that nobody asked for.
        let mut stranger = Book::default();
        assert_eq!(stranger.hear(YOU, &Letter { yes: true, ..question.clone() }, NOW), Outcome::Nothing);
        assert!(stranger.people.is_empty());

        you.say_yes(ME).unwrap();
        let yes = sent(&you, ME).remove(0);
        assert_eq!(me.hear(YOU, &yes, NOW), Outcome::Friends);
        assert_eq!(numbers(&me, YOU), numbers(&you, ME));

        // After that, the same yes again is worth nothing to somebody who removed them.
        me.remove(YOU);
        assert_eq!(me.hear(YOU, &yes, NOW), Outcome::Nothing);
        assert!(me.people.is_empty());
        // And it is not said again once it has arrived.
        you.met(ME, "Robin");
        assert!(sent(&you, ME).is_empty());
    }

    #[test]
    fn two_who_ask_at_once_become_friends_in_any_order() {
        // The server keeps only the last letter from one to the other.
        for question_arrives in [true, false] {
            let (mut me, mut you) = (Book::default(), Book::default());
            me.ask(YOU, "").unwrap();
            you.ask(ME, "").unwrap();
            let mine = sent(&me, YOU).remove(0);
            assert_eq!(me.hear(YOU, &sent(&you, ME)[0], NOW), Outcome::Friends);
            if question_arrives {
                assert_eq!(you.hear(ME, &mine, NOW), Outcome::Friends);
            }
            let yes = sent(&me, YOU).remove(0);
            assert!(yes.yes);
            you.hear(ME, &yes, NOW);
            assert!(numbers(&me, YOU).iter().any(|n| numbers(&you, ME).contains(n)));
        }
    }

    #[test]
    fn who_was_turned_down_or_blocked_is_not_heard_again() {
        let question = Letter { to: ME, number: [5; 16], yes: false, at: NOW, name: "Robin".into() };
        let again = Letter { number: [6; 16], ..question.clone() };
        let mut me = Book::default();
        me.hear(YOU, &question, NOW);
        me.say_no(YOU, NOW);
        assert_eq!(me.hear(YOU, &again, NOW + 1), Outcome::Nothing);
        assert!(me.letters().is_empty(), "a no is never sent");
        let later = NOW + NO_LASTS + 1;
        assert_eq!(me.hear(YOU, &Letter { at: later, ..again.clone() }, later), Outcome::Wants);
        me.block(YOU, "");
        assert_eq!(me.hear(YOU, &again, NOW), Outcome::Nothing);
        assert!(me.is_blocked(YOU) && me.letters().is_empty());
        assert!(me.ask(YOU, "").is_err());
    }

    #[test]
    fn the_file_survives_and_a_damaged_one_is_kept_aside() {
        let folder = std::env::temp_dir().join(format!("zoomer-friends-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let mut book = Book::open(&folder);
        book.ask(YOU, "Jo \"the hook\"").unwrap();
        book.block(ME, "");
        for (i, bond) in [
            Bond::Friend { numbers: vec![[7; 16], [8; 16]], owe: Some([7; 16]) },
            Bond::Friend { numbers: vec![[7; 16]], owe: None },
            Bond::Wants([3; 16]),
            Bond::Declined(NOW),
        ]
        .into_iter()
        .enumerate()
        {
            book.put(Code([10 + i as u8; 16]), "Zoë of the 9th", bond);
        }
        book.save();
        let file = folder.join("friends.txt");
        let good = fs::read(&file).unwrap();
        assert_eq!(Book::open(&folder).people, book.people);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);

        // Half of it is gone. What can still be read is, and the rest is not lost either.
        fs::write(&file, &good[..good.len() / 2]).unwrap();
        let mut book = Book::open(&folder);
        assert!(!book.people.is_empty());
        book.block(YOU, "");
        book.save();
        assert_eq!(fs::read(folder.join("friends-damaged-1.txt")).unwrap(), &good[..good.len() / 2]);
        // Something of a later version has a place of its own.
        fs::write(&file, "# Zoomer friends 2\nsomething new\n").unwrap();
        Book::open(&folder);
        assert!(folder.join("friends-damaged-2.txt").exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
