//! What style points buy. Everything in here is only for looks and sounds: nothing makes
//! a car faster or a ball fly further.
//!
//! To add something, add one entry to `ITEMS` after the last one of its shelf, with its
//! shape in `trim`, `people::parts` or `audio::horn`. The shop, saving, sending it to the
//! other players and drawing it follow from there.

use crate::{
    art::Rgb,
    people::{Character, Slot},
    trim::{self, Painter, PlateLook},
};

/// A kind of thing, and a page of the shop. Only add new ones at the end of `WORN`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shelf {
    Paint,
    Finish,
    Stripes,
    Wheels,
    Glow,
    Plate,
    Ball,
    Trail,
    Horn,
    /// These two are parts of the driver.
    Clothes,
    Moves,
}

impl Shelf {
    /// In the order of the shop.
    pub const ALL: [Shelf; 11] = [
        Shelf::Paint,
        Shelf::Finish,
        Shelf::Stripes,
        Shelf::Wheels,
        Shelf::Glow,
        Shelf::Plate,
        Shelf::Ball,
        Shelf::Trail,
        Shelf::Clothes,
        Shelf::Moves,
        Shelf::Horn,
    ];

    /// Those that a `Wear` has a place for, in the order they are sent in.
    const WORN: [Shelf; WORN] = [
        Shelf::Paint,
        Shelf::Finish,
        Shelf::Stripes,
        Shelf::Wheels,
        Shelf::Glow,
        Shelf::Plate,
        Shelf::Ball,
        Shelf::Trail,
        Shelf::Horn,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Shelf::Paint => "Paint",
            Shelf::Finish => "Finish",
            Shelf::Stripes => "Stripes",
            Shelf::Wheels => "Wheels",
            Shelf::Glow => "Glow",
            Shelf::Plate => "Plate",
            Shelf::Ball => "Ball",
            Shelf::Trail => "Trail",
            Shelf::Clothes => "Clothes",
            Shelf::Moves => "Moves",
            Shelf::Horn => "Horn",
        }
    }

    pub fn items(self) -> impl Iterator<Item = &'static Item> {
        ITEMS.iter().filter(move |i| i.shelf() == self)
    }
}

#[derive(Clone, Copy)]
pub enum Make {
    Paint(Rgb),
    /// Both of these work on the painted parts of a finished car.
    Finish(fn(&mut Painter)),
    Stripes(fn(&mut Painter)),
    /// One wheel from its radius and half its width, lying down with its outside up.
    Wheels(fn(f32, f32) -> crate::art::Shape),
    /// Colors that take turns around the car.
    Glow(&'static [Rgb]),
    Plate(PlateLook),
    /// The color of the mark in this direction from the middle of the ball, if there is one.
    /// Gets the color of the ball too, which has to stay the most of it.
    Ball(fn(bevy::prelude::Vec3, Rgb) -> Option<Rgb>),
    /// One piece of the trail: which one, and the color of the ball. About 1 in size.
    Trail(fn(usize, Rgb) -> crate::art::Shape),
    /// A place in `audio::horn::BOUGHT`.
    Horn(usize),
    /// The key of a part in `people::parts`.
    Part(Slot, &'static str),
}

pub struct Item {
    /// As written in the settings file. Never change these.
    pub key: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    /// In style points. The bot makes about 2,000 in a round, from 600 to 6,000 depending on
    /// the car and the road, and people who slide past traffic make more.
    pub price: u32,
    pub make: Make,
}

impl Item {
    pub fn shelf(&self) -> Shelf {
        match self.make {
            Make::Paint(_) => Shelf::Paint,
            Make::Finish(_) => Shelf::Finish,
            Make::Stripes(_) => Shelf::Stripes,
            Make::Wheels(_) => Shelf::Wheels,
            Make::Glow(_) => Shelf::Glow,
            Make::Plate(_) => Shelf::Plate,
            Make::Ball(_) => Shelf::Ball,
            Make::Trail(_) => Shelf::Trail,
            Make::Horn(_) => Shelf::Horn,
            Make::Part(Slot::Celebration, _) => Shelf::Moves,
            Make::Part(..) => Shelf::Clothes,
        }
    }

    /// Where the driver wears it: the slot and the part's place in its table.
    fn part(&self) -> Option<(Slot, u8)> {
        let Make::Part(slot, key) = self.make else { return None };
        slot.parts().iter().position(|p| p.key == key).map(|at| (slot, at as u8))
    }
}

const fn item(key: &'static str, name: &'static str, price: u32, make: Make, blurb: &'static str) -> Item {
    Item { key, name, blurb, price, make }
}

/// Red is only for tail lights and hot pink only for the ball, so neither is for sale.
/// Only add new ones after the last of their shelf: their place there is what is sent.
pub static ITEMS: [Item; 57] = [
    item("midnight", "Midnight", 1_000, Make::Paint(0x2A2F63), "The color of the last hole of the day"),
    item("mint", "Peppermint", 1_000, Make::Paint(0x9FE0C4), "Fresh, and so are you"),
    item("lilac", "Lilac", 1_500, Make::Paint(0xB99AE0), "Not pink. We checked"),
    item("lime", "Radioactive lime", 2_250, Make::Paint(0xB6E03A), "Can be seen from the next course"),
    item("gold", "Trophy gold", 10_000, Make::Paint(0xE3A92B), "For those who have won, or would like to look it"),

    item("matte", "Matte", 1_250, Make::Finish(trim::matte), "No shine at all, like a chalkboard"),
    item("two_tone", "Two-tone", 1_750, Make::Finish(trim::two_tone), "Two colors for the price of one"),
    item("dusk", "Into the dusk", 3_000, Make::Finish(trim::dusk), "Darker and darker towards the back"),
    item("halftone", "Hot off the press", 4_000, Make::Finish(trim::halftone), "Printed dots that get bigger towards the back"),
    item("pearl", "Pearl", 6_000, Make::Finish(trim::pearl), "Another color from every side"),

    item("swoosh", "Go-faster stripe", 1_250, Make::Stripes(trim::swoosh), "Does not make you go faster"),
    item("number", "Number one", 1_750, Make::Stripes(trim::number), "Everybody else is number two"),
    item("argyle_car", "Argyle", 2_250, Make::Stripes(trim::argyle), "A golf sweater for your car"),
    item("checks_car", "Finish line", 2_500, Make::Stripes(trim::checks), "A checkered tail. You are already there"),
    item("flames", "Hot rod flames", 3_500, Make::Stripes(trim::flames), "Runs on barbecue sauce"),
    item("cow", "Dairy cow", 3_500, Make::Stripes(trim::cow), "Moo"),
    item("shark", "Land shark", 5_000, Make::Stripes(trim::shark), "Traffic is only krill"),

    item("whitewall", "Whitewalls", 1_500, Make::Wheels(trim::whitewall), "For a slow drive to the club house"),
    item("golden", "Gold spokes", 3_500, Make::Wheels(trim::golden), "Eight of them on every wheel"),
    item("turbofan", "Turbofans", 3_500, Make::Wheels(trim::turbofan), "Flat covers from long races at night"),
    item("citrus", "Orange slices", 2_500, Make::Wheels(trim::citrus), "Freshly squeezed around every bend"),
    item("donut", "Doughnuts", 4_500, Make::Wheels(trim::donut), "With sprinkles. Do not lick"),

    item("glow_teal", "Lagoon glow", 2_500, Make::Glow(&[0x25E0D0]), "The street lights up under you"),
    item("glow_amber", "Lantern glow", 2_500, Make::Glow(&[0xFFB52E]), "Warm, like a street cafe"),
    item("glow_lime", "Reactor glow", 2_500, Make::Glow(&[0xA8F03C]), "Perfectly safe"),
    item("glow_violet", "Night club glow", 3_750, Make::Glow(&[0x8A62FF]), "Your name is on the list"),
    item("glow_disco", "Disco floor", 8_000, Make::Glow(&[0x25E0D0, 0xFFB52E, 0x8A62FF, 0xA8F03C]), "All of them at once"),

    item("plate_night", "Black and amber", 750, Make::Plate(PlateLook { base: 0x241D3A, ink: 0xF5B82E, margin: 0.0, extra: trim::frame }), "Like the old days"),
    item("plate_green", "Fairway", 750, Make::Plate(PlateLook { base: 0x2F6B55, ink: 0xFBEBCF, margin: 0.09, extra: trim::flag }), "With a flag on the green"),
    item("plate_europe", "Continental", 1_000, Make::Plate(PlateLook { base: 0xFBEBCF, ink: 0x241D3A, margin: 0.075, extra: trim::continental }), "Drives on the right, mostly"),
    item("plate_sunset", "Sunset state", 1_250, Make::Plate(PlateLook { base: 0xF7C873, ink: 0x3A2A5E, margin: 0.0, extra: trim::sunset }), "Wish you were here"),
    item("plate_gold", "Gold bar", 3_000, Make::Plate(PlateLook { base: 0xF0BE3C, ink: 0x5A3A12, margin: 0.0, extra: trim::bolts }), "999.9 fine"),

    item("ball_dimples", "Dimples", 1_000, Make::Ball(trim::dimples), "A proper golf ball at last"),
    item("ball_stars", "Stars", 1_750, Make::Ball(trim::stars), "Cream stars all around"),
    item("ball_swirl", "Lollipop", 2_250, Make::Ball(trim::swirl), "Watch it spin"),
    item("ball_smile", "Smile", 3_000, Make::Ball(trim::smile), "Happy to be hit"),
    item("ball_eight", "Eight ball", 3_000, Make::Ball(trim::eight), "Wrong table, right attitude"),

    item("trail_stars", "Falling stars", 2_000, Make::Trail(trim::trail_stars), "Make a wish and brake"),
    item("trail_rings", "Smoke rings", 2_000, Make::Trail(trim::trail_rings), "Blown by a very fast ball"),
    item("trail_confetti", "Confetti", 3_000, Make::Trail(trim::trail_confetti), "Every shot is a party"),
    item("trail_ducks", "Ducklings", 5_500, Make::Trail(trim::trail_ducks), "They think it is their mother"),

    item("horn_duck", "Duck", 1_250, Make::Horn(0), "Quack quack quack"),
    item("horn_train", "Freight train", 2_250, Make::Horn(1), "Two miles long and not stopping"),
    item("horn_cucaracha", "La Cucaracha", 3_000, Make::Horn(2), "Always plays to the end"),
    item("horn_fanfare", "Royal fanfare", 3_000, Make::Horn(3), "Make way, make way"),
    item("horn_goat", "Goat", 3_750, Make::Horn(4), "The greatest of all time"),

    item("hat_top", "Top hat", 1_250, Make::Part(Slot::Hat, "top_hat"), "For the opera, or the ninth hole"),
    item("hat_propeller", "Propeller cap", 1_750, Make::Part(Slot::Hat, "propeller"), "No, it does not fly"),
    item("hat_cone", "Traffic cone", 2_250, Make::Part(Slot::Hat, "cone"), "Souvenir of a good evening"),
    item("hat_green", "Hole in one", 4_000, Make::Part(Slot::Hat, "green"), "A whole green on your head, flag and all"),
    item("top_racer", "Racing suit", 2_250, Make::Part(Slot::Top, "racer"), "The top half is the fast half"),
    item("top_robe", "Bathrobe", 2_750, Make::Part(Slot::Top, "robe"), "Up early, dressed late"),
    item("shoes_bunny", "Bunny slippers", 2_000, Make::Part(Slot::Shoes, "bunny"), "Good grip on every pedal"),

    item("move_robot", "The robot", 1_500, Make::Part(Slot::Celebration, "robot"), "Does. Not. Compute."),
    item("move_chicken", "The chicken", 2_250, Make::Part(Slot::Celebration, "chicken"), "Weddings will never be the same"),
    item("move_guitar", "Air guitar", 3_000, Make::Part(Slot::Celebration, "guitar"), "The solo has eleven minutes"),
    item("move_moonwalk", "Backwards walk", 4_500, Make::Part(Slot::Celebration, "moonwalk"), "Looks forward, goes back"),
];

pub fn find(key: &str) -> Option<&'static Item> {
    ITEMS.iter().find(|i| i.key == key)
}

/// The item that sells this part of a driver. Most parts are free and have none.
pub fn sells(slot: Slot, part: u8) -> Option<&'static Item> {
    let key = slot.parts().get(part as usize)?.key;
    ITEMS.iter().find(|i| matches!(i.make, Make::Part(s, k) if s == slot && k == key))
}

const WORN: usize = 9;
/// The size of a `Wear` on the network.
pub const BYTES: usize = WORN;

/// What a car, a ball and a horn have on: for each shelf 0 for the usual, or the place of
/// the item there plus one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Wear([u8; WORN]);

impl Wear {
    /// From another player, so it may be anything. Whatever this version of the game
    /// doesn't have becomes the usual.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut it = Self::default();
        for ((to, &from), shelf) in it.0.iter_mut().zip(bytes).zip(Shelf::WORN) {
            if from as usize <= shelf.items().count() {
                *to = from;
            }
        }
        it
    }

    pub fn bytes(&self) -> &[u8; BYTES] {
        &self.0
    }

    pub fn on(&self, shelf: Shelf) -> Option<&'static Item> {
        let at = Shelf::WORN.iter().position(|s| *s == shelf)?;
        shelf.items().nth((self.0[at] as usize).checked_sub(1)?)
    }

    /// Something else on a shelf, or the usual again.
    fn put(&mut self, shelf: Shelf, item: Option<&'static Item>) {
        let Some(at) = Shelf::WORN.iter().position(|s| *s == shelf) else { return };
        let place = item.and_then(|item| shelf.items().position(|i| i.key == item.key));
        self.0[at] = place.map_or(0, |p| p as u8 + 1);
    }

    /// Only what changes how the car looks.
    pub fn of_car(mut self) -> Self {
        for shelf in [Shelf::Ball, Shelf::Trail, Shelf::Horn] {
            self.put(shelf, None);
        }
        self
    }

    /// Everything that can be seen.
    pub fn silent(mut self) -> Self {
        self.put(Shelf::Horn, None);
        self
    }

    /// Only what changes the ball and its trail.
    pub fn of_ball(self) -> Self {
        let mut it = Self::default();
        for shelf in [Shelf::Ball, Shelf::Trail] {
            it.put(shelf, self.on(shelf));
        }
        it
    }

    /// The number of a bought horn plus one, or 0.
    pub fn horn(&self) -> u8 {
        match self.on(Shelf::Horn).map(|i| i.make) {
            Some(Make::Horn(which)) => which as u8 + 1,
            _ => 0,
        }
    }

    /// For the settings file.
    pub fn to_text(self) -> String {
        let keys: Vec<_> = Shelf::WORN.iter().filter_map(|s| self.on(*s)).map(|i| i.key).collect();
        keys.join(" ")
    }

    /// Unknown names are left out.
    pub fn from_text(text: &str) -> Self {
        let mut it = Self::default();
        for item in text.split_whitespace().filter_map(find) {
            it.put(item.shelf(), Some(item));
        }
        it
    }
}

/// Everything a player shows to others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outfit {
    pub driver: Character,
    pub wear: Wear,
}

impl Outfit {
    pub fn has_on(&self, item: &'static Item) -> bool {
        match item.part() {
            Some((slot, part)) => self.driver.pick(slot).part == part,
            None => self.wear.on(item.shelf()).is_some_and(|i| i.key == item.key),
        }
    }

    pub fn put_on(&mut self, item: &'static Item) {
        match item.part() {
            Some((slot, part)) => self.driver.wear_part(slot, part),
            None => self.wear.put(item.shelf(), Some(item)),
        }
    }

    pub fn take_off(&mut self, item: &'static Item) {
        if !self.has_on(item) {
            return;
        }
        match item.part() {
            Some((slot, _)) => self.driver.wear_part(slot, 0),
            None => self.wear.put(item.shelf(), None),
        }
    }

    /// Takes off whatever `owns` doesn't agree with.
    pub fn only(&mut self, owns: impl Fn(&Item) -> bool) {
        for item in ITEMS.iter().filter(|i| !owns(i)) {
            self.take_off(item);
        }
    }
}

/// Keys of bought things may come from a newer version of the game. They are kept, so
/// that nobody loses what they paid for by playing an older one.
pub fn read_bought(text: &str) -> Vec<String> {
    let fits = |key: &&str| key.len() <= 32 && key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    let mut bought: Vec<String> = Vec::new();
    for key in text.split_whitespace().filter(fits).take(500) {
        if !bought.iter().any(|b| b == key) {
            bought.push(key.into());
        }
    }
    bought
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use bevy::prelude::*;

    #[test]
    fn keys_are_unique_and_every_shelf_has_a_handful() {
        for (i, item) in ITEMS.iter().enumerate() {
            assert!(ITEMS[..i].iter().all(|o| o.key != item.key && o.name != item.name), "{} is there twice", item.key);
            assert_eq!(read_bought(item.key), [item.key], "can't be saved");
            assert!((500..=12_000).contains(&item.price), "{}", item.key);
            if let Make::Part(..) = item.make {
                let (slot, part) = item.part().unwrap_or_else(|| panic!("{} has no part", item.key));
                assert_eq!(sells(slot, part).unwrap().key, item.key);
                assert!(part > 0, "the first of a slot is what it falls back to");
            }
        }
        for shelf in Shelf::ALL {
            assert!((4..=7).contains(&shelf.items().count()), "{shelf:?}");
        }
    }

    #[test]
    fn nothing_for_sale_looks_like_the_ball_or_a_tail_light() {
        for item in &ITEMS {
            let colors = match item.make {
                Make::Paint(c) => vec![c],
                Make::Glow(all) => all.to_vec(),
                Make::Plate(p) => vec![p.base, p.ink],
                _ => continue,
            };
            for rgb in colors {
                let hsl = Hsla::from(Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8));
                let loud = hsl.saturation > 0.45 && hsl.lightness > 0.3;
                assert!(!loud || (24.0..285.0).contains(&hsl.hue), "{}: hue {}", item.key, hsl.hue);
            }
        }
    }

    #[test]
    fn whatever_arrives_is_safe_to_draw() {
        for bytes in [&[][..], &[255; 40], &[0; 3], &[1, 200, 1]] {
            let wear = Wear::from_bytes(bytes);
            assert_eq!(Wear::from_bytes(wear.bytes()), wear);
            Shelf::ALL.iter().for_each(|s| drop(wear.on(*s)));
        }
        assert_eq!(Wear::from_bytes(&[255; 40]), Wear::default());
        // One bad byte only loses itself.
        let wear = Wear::from_bytes(&[2, 99, 1]);
        assert_eq!(wear.on(Shelf::Paint).unwrap().key, "mint");
        assert!(wear.on(Shelf::Finish).is_none());
        assert_eq!(wear.on(Shelf::Stripes).unwrap().key, "swoosh");
        for shelf in Shelf::WORN {
            for (i, item) in shelf.items().enumerate() {
                let mut wear = Wear::default();
                wear.put(shelf, Some(item));
                assert_eq!(wear.on(shelf).unwrap().key, item.key);
                assert_eq!(Wear::from_bytes(wear.bytes()), wear);
                assert_eq!(Wear::from_text(&wear.to_text()), wear);
                assert_eq!(wear.bytes().iter().copied().max(), Some(i as u8 + 1));
            }
        }
        assert!(crate::people::BYTES + crate::plate::LENGTH + BYTES <= protocol::MAX_LOOK);
    }

    #[test]
    fn buying_takes_points_once_and_only_if_there_are_enough() {
        let mut s = Settings::default();
        let (paint, hat) = (find("midnight").unwrap(), find("hat_top").unwrap());
        s.style_points = paint.price + hat.price - 1;
        assert!(!s.has(paint) && s.buy(paint) && s.has(paint));
        assert_eq!(s.style_points, hat.price - 1);
        assert!(!s.buy(paint), "twice");
        assert!(!s.buy(hat) && !s.has(hat), "one point short");
        assert_eq!(s.style_points, hat.price - 1);
        s.style_points += 1;
        assert!(s.buy(hat));
        assert_eq!((s.style_points, s.bought.len()), (0, 2));
    }

    #[test]
    fn things_go_on_and_off_one_per_shelf() {
        let mut s = Settings { style_points: 1_000_000, ..default() };
        let usual = s.outfit();
        for item in &ITEMS {
            assert!(!s.outfit().has_on(item), "{} is on by default", item.key);
            assert!(s.buy(item));
            let mut now = s.outfit();
            now.put_on(item);
            assert!(now.has_on(item), "{}", item.key);
            let shelf = item.shelf().items().filter(|i| now.has_on(i)).count();
            assert_eq!(shelf, 1, "{}", item.key);
            now.take_off(item);
            assert!(!now.has_on(item) && now.wear == usual.wear, "{}", item.key);
        }
    }

    #[test]
    fn only_what_was_bought_can_be_worn() {
        let mut s = Settings::default();
        let mut wish = s.outfit();
        for key in ["gold", "shark", "horn_goat", "hat_green", "move_robot"] {
            wish.put_on(find(key).unwrap());
        }
        s.set_outfit(wish);
        s.style_points = 1_000_000;
        assert!(s.buy(find("shark").unwrap()) && s.buy(find("hat_green").unwrap()));
        s.clamp();
        let now = s.outfit();
        let left: Vec<_> = ITEMS.iter().filter(|i| now.has_on(i)).map(|i| i.key).collect();
        assert_eq!(left, ["shark", "hat_green"]);
    }

    #[test]
    fn everything_free_stays_free() {
        // As many as there were before the shop opened.
        let free = [5, 4, 6, 5, 7, 6, 6, 5, 5, 5, 5];
        for (slot, count) in Slot::ALL.into_iter().zip(free) {
            let now = (0..slot.parts().len()).filter(|p| sells(slot, *p as u8).is_none()).count();
            assert_eq!(now, count, "{slot:?}");
        }
        for seed in 1..500 {
            let who = Character::random(seed * 7919);
            let sold = Slot::ALL.iter().any(|s| sells(*s, who.pick(*s).part).is_some());
            assert!(!sold, "a random driver wears something that costs points");
        }
    }
}
