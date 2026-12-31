//! Drivers with a look and a personality. A character is pure data: a voice and one
//! pick for each slot. `parts` turns picks into shapes, `rig` puts the limbs together
//! and moves them, `seat` puts people in cars, `cast` lists the ready-made people and `barks` lets them talk.
//!
//! To add a part, such as a hat, add one entry with its shape to the end of its table
//! in `parts`. The menu, saving, sending and the cockpit pick it up from there. It is
//! free, unless `shop::ITEMS` names it.

pub mod barks;
pub mod cast;
pub mod clothes;
pub mod fine;
pub mod folk;
pub mod gestures;
pub mod grip;
pub mod glasses;
pub mod hats;
pub mod heads;
pub mod mask;
pub mod moves;
pub mod parts;
pub mod rear;
pub mod rig;
pub mod rise;
pub mod seat;
pub mod stage;
pub mod walk;
pub mod woolly;

use bevy::prelude::*;

use crate::art::Rgb;
use protocol::{Dyes, dye};
use parts::{Cover, Part};

pub fn plugin(app: &mut App) {
    app.add_plugins((barks::plugin, stage::plugin, rig::plugin, seat::plugin));
}

/// What a character is made of. Only add new ones at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Body,
    Skin,
    Hair,
    Face,
    Hat,
    Glasses,
    Top,
    Bottoms,
    Shoes,
    Gloves,
    Celebration,
    /// Of the face, as `Face` is what grows on it.
    Shape,
    Eyes,
}

impl Slot {
    pub const ALL: [Slot; 13] = [
        Slot::Body,
        Slot::Skin,
        Slot::Hair,
        Slot::Face,
        Slot::Hat,
        Slot::Glasses,
        Slot::Top,
        Slot::Bottoms,
        Slot::Shoes,
        Slot::Gloves,
        Slot::Celebration,
        Slot::Shape,
        Slot::Eyes,
    ];

    /// As they stand below each other where one puts somebody together, from the head down.
    pub const ROWS: [Slot; 13] = [
        Slot::Body,
        Slot::Skin,
        Slot::Shape,
        Slot::Eyes,
        Slot::Hair,
        Slot::Face,
        Slot::Hat,
        Slot::Glasses,
        Slot::Top,
        Slot::Bottoms,
        Slot::Shoes,
        Slot::Gloves,
        Slot::Celebration,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Slot::Body => "Body",
            Slot::Skin => "Skin",
            Slot::Hair => "Hair",
            Slot::Face => "Beard",
            Slot::Hat => "Hat",
            Slot::Glasses => "Glasses",
            Slot::Top => "Top",
            Slot::Bottoms => "Bottoms",
            Slot::Shoes => "Shoes",
            Slot::Gloves => "Gloves",
            Slot::Celebration => "Celebration",
            Slot::Shape => "Face",
            Slot::Eyes => "Eyes",
        }
    }

    /// As written in the settings file, where the names from before there were face shapes stay.
    fn key(self) -> String {
        match self {
            Slot::Face => "face".into(),
            Slot::Shape => "shape".into(),
            _ => self.name().to_lowercase(),
        }
    }

    pub fn parts(self) -> &'static [Part] {
        parts::table(self)
    }

    /// What can be dyed in a color of their own. Nobody mixes skin or eyes.
    pub fn takes_dye(self) -> bool {
        matches!(self, Slot::Hair | Slot::Face | Slot::Hat | Slot::Glasses | Slot::Top | Slot::Bottoms | Slot::Shoes | Slot::Gloves)
    }

    pub fn palette(self) -> &'static [(&'static str, Rgb)] {
        match self {
            Slot::Skin => &SKINS,
            Slot::Eyes => &EYES,
            _ => &PAINTS,
        }
    }
}

/// Colors for everything but skin. Red is only for tail lights and hot pink only for
/// the ball, so neither is here. Only add new ones at the end.
pub const PAINTS: [(&str, Rgb); 26] = [
    ("cream", 0xFBEBCF),
    ("teal", 0x17A398),
    ("amber", 0xF5B82E),
    ("orange", 0xE0733C),
    ("rust", 0xC65A3A),
    ("navy", 0x34417A),
    ("sky", 0x5C8FB8),
    ("mint", 0x9ED9BE),
    ("pine", 0x2F6B55),
    ("lime", 0xB9D14A),
    ("olive", 0x7C7636),
    ("tan", 0xC98B5A),
    ("brown", 0x6B4A3A),
    ("plum", 0x8C5F86),
    ("lilac", 0xC3A6D8),
    ("ink", 0x2B2347),
    ("stone", 0xDCCDBE),
    ("silver", 0xA9A9BC),
    ("gray", 0x7C768E),
    ("blond", 0xE8C468),
    ("black", 0x1D1830),
    ("charcoal", 0x43444C),
    ("moss", 0x54573F),
    ("drab", 0x6A6650),
    ("frost", 0xD5D8E0),
    ("cherry", 0x8E2F4A),
];

/// People who are made up have one of the first so many of `PAINTS`, or everybody beside the road would change
/// their clothes whenever there is a new one.
const COMMON: usize = 21;

pub const SKINS: [(&str, Rgb); 9] = [
    ("porcelain", 0xF6D3B8),
    ("peach", 0xEDB995),
    ("honey", 0xD99E6E),
    ("copper", 0xB9775A),
    ("chestnut", 0x94593F),
    ("umber", 0x6E4230),
    ("espresso", 0x4A2C28),
    ("carsick", 0x9CC79A),
    ("moonlit", 0xA9A6D6),
];

/// What color eyes have.
pub const EYES: [(&str, Rgb); 8] = [
    ("dark", 0x46302E),
    ("brown", 0x7A4A32),
    ("hazel", 0xA07A3E),
    ("green", 0x4F8A62),
    ("blue", 0x5F9BD1),
    ("gray", 0x8390A6),
    ("golden", 0xE0A83A),
    ("violet", 0x8A6CC4),
];

/// The first so many of `SKINS` are nobody's costume.
const HUMAN: u8 = 7;

/// One part and its colors, as places in their tables.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Pick {
    pub part: u8,
    pub colors: [u8; 2],
    /// Which of `clothes::styles`.
    pub style: u8,
    /// Mixed on the wheel, in place of those above, which are then the nearest there are: for whoever doesn't get to know.
    pub own: [Option<Rgb>; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Character {
    /// Whose lines they speak: a place in `cast::CAST`.
    pub voice: u8,
    pub picks: [Pick; Slot::ALL.len()],
}

impl Default for Character {
    fn default() -> Self {
        cast::look(0)
    }
}

/// What the driver sees of themselves, left then right for the hands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arms {
    pub hands: [Rgb; 2],
    pub forearm: Rgb,
    pub sleeve: Rgb,
}

/// Goes up only if the layout of the bytes changes, not for new parts or colors.
const VERSION: u8 = 2;
/// How many slots there were in the first version. Whoever was saved then has the face of their voice.
const BEFORE: usize = 11;
/// The second color shares its byte with the style, which is above it. Before there were styles, that was always 0.
const COLOR_BITS: u32 = 6;
/// The size of a character on the network.
pub const BYTES: usize = 2 + 3 * Slot::ALL.len();

impl Character {
    /// Every slot on its first part, which is what unknown parts turn into.
    pub(crate) fn plain() -> Self {
        Self { voice: 0, picks: Slot::ALL.map(|s| Self::first(s)) }
    }

    /// The shape of the face and the eyes of whoever has this voice, for those who were made before one could choose.
    fn with_own_face(mut self) -> Self {
        let own = cast::CAST.get(self.voice as usize).unwrap_or(&cast::CAST[0]);
        let part = |slot: Slot, key| slot.parts().iter().position(|p| p.key == key).unwrap_or(0) as u8;
        self.picks[Slot::Shape as usize] = Pick { part: part(Slot::Shape, own.shape), ..default() };
        let color = EYES.iter().position(|c| c.0 == own.eyes.1).unwrap_or(0) as u8;
        self.picks[Slot::Eyes as usize] = Pick { part: part(Slot::Eyes, own.eyes.0), colors: [color, 0], ..default() };
        self
    }

    fn first(slot: Slot) -> Pick {
        Pick { colors: slot.parts()[0].colors(slot), ..default() }
    }

    pub fn pick(&self, slot: Slot) -> Pick {
        self.picks[slot as usize]
    }

    pub fn part(&self, slot: Slot) -> &'static Part {
        slot.parts().get(self.pick(slot).part as usize).unwrap_or(&slot.parts()[0])
    }

    pub fn paint(&self, slot: Slot, which: usize) -> Rgb {
        let (pick, palette) = (self.pick(slot), slot.palette());
        pick.own[which].unwrap_or_else(|| palette.get(pick.colors[which] as usize).unwrap_or(&palette[0]).1)
    }

    /// In a color from the wheel, or in one of the ready-made ones.
    pub fn dye(&mut self, slot: Slot, which: usize, color: Rgb) {
        if !slot.takes_dye() {
            return;
        }
        let away = |c: Rgb| [16, 8, 0].map(|at| (c >> at & 255) as i32 - (color >> at & 255) as i32).iter().map(|d| d * d).sum::<i32>();
        let near = (0..slot.palette().len()).min_by_key(|i| away(slot.palette()[*i].1)).unwrap_or(0);
        let pick = &mut self.picks[slot as usize];
        (pick.colors[which], pick.own[which]) = (near as u8, Some(color));
    }

    pub fn dye_ready_made(&mut self, slot: Slot, which: usize, color: u8) {
        let pick = &mut self.picks[slot as usize];
        (pick.colors[which], pick.own[which]) = (color, None);
    }

    /// For those who don't have the wheel.
    pub fn without_own_colors(mut self) -> Self {
        self.picks.iter_mut().for_each(|p| p.own = [None; 2]);
        self
    }

    /// For others: the colors that are their own, and `with_dyes` puts them back.
    pub fn add_dyes(&self, dyes: &mut Dyes) {
        for slot in Slot::ALL {
            for (which, color) in self.pick(slot).own.into_iter().enumerate() {
                color.into_iter().for_each(|c| dyes.put(Self::place(slot, which), c));
            }
        }
    }

    pub fn with_dyes(mut self, dyes: &Dyes) -> Self {
        for (slot, which) in Slot::ALL.into_iter().flat_map(|s| [(s, 0), (s, 1)]) {
            if let Some(color) = dyes.get(Self::place(slot, which)) {
                self.dye(slot, which, dye::allowed(color));
            }
        }
        self
    }

    /// 0 is the paint of the car.
    fn place(slot: Slot, which: usize) -> u8 {
        (1 + slot as usize * 2 + which) as u8
    }

    /// What there is to choose for what they wear there. Nothing for most things.
    pub fn styles(&self, slot: Slot) -> &'static [(&'static str, clothes::Print)] {
        clothes::styles(slot, self.part(slot).key)
    }

    /// The name of their style and what it looks like.
    pub fn style(&self, slot: Slot) -> Option<(&'static str, clothes::Print)> {
        let all = self.styles(slot);
        all.get(self.pick(slot).style as usize).or(all.first()).copied()
    }

    pub fn print(&self, slot: Slot) -> clothes::Print {
        self.style(slot).map_or(clothes::Print::Own, |s| s.1)
    }

    pub fn step_style(&mut self, slot: Slot, by: i32) {
        let count = self.styles(slot).len().max(1) as i32;
        let style = &mut self.picks[slot as usize].style;
        *style = (*style as i32 + by).rem_euclid(count) as u8;
    }

    /// Parts and colors that this version of the game doesn't have become defaults.
    fn tidy(mut self) -> Self {
        self.voice = if (self.voice as usize) < cast::CAST.len() { self.voice } else { 0 };
        for (slot, pick) in Slot::ALL.into_iter().zip(&mut self.picks) {
            let Some(part) = slot.parts().get(pick.part as usize) else {
                *pick = Self::first(slot);
                continue;
            };
            for (color, usual) in pick.colors.iter_mut().zip(part.colors(slot)) {
                if *color as usize >= slot.palette().len() {
                    *color = usual;
                }
            }
            if pick.style as usize >= clothes::styles(slot, part.key).len() {
                pick.style = 0;
            }
        }
        self
    }

    /// The next part that `may` be worn.
    pub fn step_part(&mut self, slot: Slot, by: i32, may: impl Fn(u8) -> bool) {
        let count = slot.parts().len() as i32;
        let now = self.pick(slot).part as i32;
        let next = (1..count).map(|i| (now + by * i).rem_euclid(count) as u8).find(|p| may(*p));
        if let Some(part) = next {
            self.wear_part(slot, part);
        }
    }

    pub fn wear_part(&mut self, slot: Slot, part: u8) {
        let pick = &mut self.picks[slot as usize];
        (pick.part, pick.style) = (part, 0);
        // The first time a part is seen it should look the way it was drawn, but a
        // skin tone is a choice of its own.
        if !matches!(slot, Slot::Skin | Slot::Eyes) {
            (pick.colors, pick.own) = (slot.parts()[pick.part as usize].colors(slot), [None; 2]);
        }
    }

    pub fn step_color(&mut self, slot: Slot, which: usize, by: i32) {
        let count = slot.palette().len() as i32;
        let now = self.pick(slot).colors[which] as i32;
        self.dye_ready_made(slot, which, (now + by).rem_euclid(count) as u8);
    }

    /// Somebody made up of what is free.
    pub fn random(seed: u32) -> Self {
        let mut dice = Dice(seed | 1);
        let mut it = Self::plain();
        it.voice = dice.below(cast::CAST.len()) as u8;
        for (slot, pick) in Slot::ALL.into_iter().zip(&mut it.picks) {
            let parts = slot.parts();
            let free = (0..parts.len() as u8).filter(|p| !parts[usize::from(*p)].own && crate::shop::sells(slot, *p).is_none());
            let free: Vec<u8> = free.collect();
            pick.part = free[dice.below(free.len())];
            pick.colors = [(); 2].map(|_| dice.below(slot.palette().len().min(COMMON)) as u8);
        }
        // Last, so that everybody else about them stays as it was before there were any.
        for slot in Slot::ALL {
            let count = it.styles(slot).len();
            if count > 0 {
                it.picks[slot as usize].style = dice.below(count) as u8;
            }
        }
        it
    }

    /// Somebody who only stands there. What is loud is rare among them, or nobody would stand out.
    pub fn bystander(seed: u32) -> Self {
        let mut it = Self::random(seed).one_of_many();
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9) | 1);
        // Of those who would have it, one in so many does, and the others have something plain.
        for (slot, loud, one_in, plain) in [
            (Slot::Hat, ["crown", "hard_hat"], 7, "none"),
            (Slot::Shoes, ["flippers", "flippers"], 10, "trainers"),
            (Slot::Gloves, ["boxing", "rubber"], 10, "none"),
            (Slot::Gloves, ["golf", "driving"], 4, "none"),
        ] {
            if loud.contains(&it.part(slot).key) && dice.below(one_in) > 0 {
                it.picks[slot as usize].part = slot.parts().iter().position(|p| p.key == plain).unwrap_or(0) as u8;
            }
        }
        let skin = &mut it.picks[Slot::Skin as usize].colors[0];
        if *skin >= HUMAN && dice.below(7) > 0 {
            *skin = dice.below(HUMAN as usize) as u8;
        }
        it
    }

    /// In Getaway the robber hides their face, whatever hat they came with.
    pub fn as_robber(mut self) -> Self {
        let mask = Slot::Hat.parts().iter().position(|p| p.key == "ski_mask");
        self.wear_part(Slot::Hat, mask.unwrap_or(0) as u8);
        self
    }

    /// In uniform from head to toe, with their own hair and face. Every other one wears dark glasses.
    pub fn as_police(mut self, id: u8) -> Self {
        let mut wear = |slot: Slot, key: &str| self.wear_part(slot, slot.parts().iter().position(|p| p.key == key).unwrap_or(0) as u8);
        wear(Slot::Hat, "peaked");
        wear(Slot::Top, "uniform");
        wear(Slot::Bottoms, "uniform");
        wear(Slot::Shoes, "boots");
        wear(Slot::Gloves, "none");
        wear(Slot::Glasses, if id.is_multiple_of(2) { "aviators" } else { "none" });
        let ink = PAINTS.iter().position(|p| p.0 == "ink").unwrap_or(0) as u8;
        for which in 0..2 {
            self.dye_ready_made(Slot::Shoes, which, ink);
        }
        self
    }

    /// The same clothes on somebody without the finer body of the King, which is for those one meets and not for a crowd.
    pub fn one_of_many(self) -> Self {
        Self { voice: 0, ..self }
    }

    pub fn arms(&self) -> Arms {
        let skin = self.paint(Slot::Skin, 0);
        let glove = self.paint(Slot::Gloves, 0);
        let sleeve = match self.part(Slot::Top).sleeve {
            parts::WHITE_SLEEVES => parts::WHITE,
            color => self.paint(Slot::Top, color),
        };
        let hands = match self.part(Slot::Gloves).cover {
            Cover::Nothing => [skin; 2],
            Cover::Left => [glove, skin],
            Cover::All => [glove; 2],
        };
        let long = self.part(Slot::Top).cover == Cover::All;
        Arms { hands, forearm: if long { sleeve } else { skin }, sleeve }
    }

    pub fn to_bytes(self) -> [u8; BYTES] {
        let mut bytes = [0; BYTES];
        (bytes[0], bytes[1]) = (VERSION, self.voice);
        for (to, pick) in bytes[2..].chunks_exact_mut(3).zip(self.picks) {
            to.copy_from_slice(&[pick.part, pick.colors[0], pick.colors[1] | pick.style << COLOR_BITS]);
        }
        bytes
    }

    /// Never fails: whatever is missing or unknown becomes a default.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut it = Self::plain();
        if let [version @ 1..=VERSION, voice, rest @ ..] = bytes {
            it.voice = *voice;
            it = it.with_own_face();
            let rest = if *version == 1 { &rest[..rest.len().min(3 * BEFORE)] } else { rest };
            for (pick, from) in it.picks.iter_mut().zip(rest.chunks_exact(3)) {
                *pick = Pick { part: from[0], colors: [from[1], from[2] & ((1 << COLOR_BITS) - 1)], style: from[2] >> COLOR_BITS, ..default() };
            }
        }
        it.tidy()
    }

    /// For the settings file: `voice=gus; hat=paper:cream/mint; top=polo:#AF6BBA/cream/stripes; ...`
    pub fn to_text(self) -> String {
        let mut text = format!("voice={}", cast::CAST[self.voice as usize].key);
        for (slot, pick) in Slot::ALL.into_iter().zip(self.picks) {
            let color = |i: usize| pick.own[i].map_or(slot.palette()[pick.colors[i] as usize].0.into(), |c| format!("#{c:06X}"));
            text += &format!("; {}={}:{}/{}", slot.key(), self.part(slot).key, color(0), color(1));
            if let Some((name, _)) = self.style(slot).filter(|_| pick.style > 0) {
                text += &format!("/{}", written(name));
            }
        }
        text
    }

    /// Anything that can't be read keeps its default, and the rest still counts.
    pub fn from_text(text: &str) -> Self {
        let mut it = Self::plain();
        let pieces = || text.split(';').filter_map(|piece| piece.split_once('=')).map(|(name, value)| (name.trim(), value.trim()));
        if let Some((_, value)) = pieces().filter(|p| p.0 == "voice").last() {
            it.voice = cast::CAST.iter().position(|p| p.key == value).unwrap_or(0) as u8;
        }
        it = it.with_own_face();
        for (name, value) in pieces() {
            let Some(slot) = Slot::ALL.into_iter().find(|s| s.key() == name) else { continue };
            let (part, colors) = value.split_once(':').unwrap_or((value, ""));
            let Some(at) = slot.parts().iter().position(|p| p.key == part) else { continue };
            let mut pick = Pick { part: at as u8, colors: slot.parts()[at].colors(slot), ..default() };
            for (to, name) in pick.colors.iter_mut().zip(colors.split('/')) {
                if let Some(at) = slot.palette().iter().position(|c| c.0 == name) {
                    *to = at as u8;
                }
            }
            if let Some(name) = colors.split('/').nth(2) {
                pick.style = clothes::styles(slot, part).iter().position(|s| written(s.0) == name).unwrap_or(0) as u8;
            }
            it.picks[slot as usize] = pick;
            for (which, color) in colors.split('/').take(2).enumerate() {
                if let Some(color) = color.strip_prefix('#').and_then(crate::shop::read_color) {
                    it.dye(slot, which, dye::allowed(color));
                }
            }
        }
        it
    }
}

/// The name of a style in the settings file.
fn written(name: &str) -> String {
    name.to_lowercase().replace(' ', "_")
}

/// Small random numbers for things that never have to match between players.
pub struct Dice(pub u32);

impl Dice {
    pub fn new() -> Self {
        Self((crate::exact::chance() % 1_000_000_000) as u32 | 1)
    }

    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    pub fn below(&mut self, count: usize) -> usize {
        (self.next() >> 4) as usize % count.max(1)
    }

    /// 0 to 1.
    pub fn share(&mut self) -> f32 {
        self.below(10_000) as f32 / 10_000.0
    }
}

/// Does this with every one of them, on half the cores, for tests with a lot to look at. What comes out is in order.
#[cfg(test)]
fn each<J: Send, T: Send>(jobs: impl IntoIterator<Item = J>, work: impl Fn(J) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).max(1);
    let queue = std::sync::Mutex::new(jobs.into_iter().collect::<Vec<_>>().into_iter().enumerate());
    let next = || queue.lock().unwrap().next();
    let mut done: Vec<(usize, T)> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..threads).map(|_| scope.spawn(|| std::iter::from_fn(next).map(|(i, job)| (i, work(job))).collect::<Vec<_>>())).collect();
        runs.into_iter().flat_map(|run| run.join().unwrap()).collect()
    });
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_things_become_defaults_and_the_rest_stays() {
        let plain = Character::plain();
        for bytes in [&[][..], &[9; BYTES], &[VERSION]] {
            assert_eq!(Character::from_bytes(bytes), plain);
        }
        // Nobody has this voice, so they get the face of the first one.
        assert_eq!(Character::from_bytes(&[VERSION, 200, 200]), plain.with_own_face());
        let it = cast::look(1);
        let mut bytes = it.to_bytes();
        bytes[2 + 3 * Slot::Hat as usize] = 250;
        // A newer game may also send slots this one has never heard of.
        let longer = [&bytes[..], &[1, 2, 3]].concat();
        let read = Character::from_bytes(&longer);
        assert_eq!(read.pick(Slot::Hat), plain.pick(Slot::Hat));
        assert_eq!(read.pick(Slot::Top), it.pick(Slot::Top));

        let read = Character::from_text("hat=jetpack:teal; tail=long; top=tuxedo:nope/teal; ;=");
        assert_eq!(read.pick(Slot::Hat), plain.pick(Slot::Hat));
        assert_eq!(read.part(Slot::Top).key, "tuxedo");
        assert_eq!(read.paint(Slot::Top, 1), PAINTS[1].1);
    }

    #[test]
    fn styles_fit_beside_the_colors() {
        assert!(Slot::ALL.iter().all(|slot| slot.palette().len() <= 1 << COLOR_BITS));
        for slot in Slot::ALL {
            for part in 0..slot.parts().len() as u8 {
                let mut it = Character::plain();
                it.wear_part(slot, part);
                let count = it.styles(slot).len();
                assert!(count <= clothes::MOST);
                for style in 0..count.max(1) {
                    assert_eq!(it.pick(slot).style as usize, style);
                    assert_eq!(Character::from_bytes(&it.to_bytes()), it);
                    assert_eq!(Character::from_text(&it.to_text()), it);
                    // Whoever was there before looks the same as ever, in a file and on the network.
                    let bytes = it.to_bytes();
                    assert_eq!(bytes[4 + 3 * slot as usize] == it.pick(slot).colors[1], style == 0);
                    it.step_style(slot, 1);
                }
                assert_eq!(it.pick(slot).style, 0);
            }
        }
        let it = Character::from_text("top=polo:teal/cream/spaghetti; hat=none:teal/teal/stripes");
        assert_eq!((it.pick(Slot::Top).style, it.pick(Slot::Hat).style), (0, 0));
    }
}
