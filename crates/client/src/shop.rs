//! What style points buy, and what is earned instead. Everything in here is only for looks and
//! sounds: nothing makes a car faster or a ball fly further.
//!
//! To add something, add one entry to `ITEMS` after the last one of its shelf, with its
//! shape in `trim`, `people::parts`, `epic` or `audio::horn`. The shop, saving, sending it to the
//! other players and drawing it follow from there. What is `earned` also needs a line in
//! `feats::FEATS` that says what for.
//!
//! A new shelf goes at the end of `Shelf::WORN`. What is on those after the first `BYTES` is sent
//! behind everything else, so versions of the game that don't know them never notice.
//!
//! How a car stands is in a `Wear` too, but it is free and on no shelf. See `tuning`.

use protocol::{Dyes, Tune, dye};
use sim::CarKind;

use crate::{
    art::{Rgb, Surface},
    epic::{blasts::{self, Blast}, bobbles, buddies, doll::Doll, entrance::{self, Entrance}, smoke::Smoke},
    people::{Character, Slot},
    speakers::{Sound, Wood},
    trim::{self, Painter, PlateLook},
};

/// A tab of the shop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Aisle {
    Car,
    Extras,
    Driver,
    Ball,
    Bikes,
}

impl Aisle {
    pub const ALL: [Aisle; 5] = [Aisle::Car, Aisle::Extras, Aisle::Driver, Aisle::Ball, Aisle::Bikes];

    pub fn name(self) -> &'static str {
        match self {
            Aisle::Car => "Car",
            Aisle::Extras => "Extras",
            Aisle::Driver => "Driver",
            Aisle::Ball => "Ball",
            Aisle::Bikes => "Bikes",
        }
    }

    pub fn shelves(self) -> impl Iterator<Item = Shelf> {
        Shelf::ALL.into_iter().filter(move |s| s.aisle() == self)
    }
}

/// A kind of thing, and a group on a tab of the shop. Only add new ones at the end of `WORN`.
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
    /// What goes off when a ball drops in.
    Blast,
    /// On the roof.
    Buddy,
    /// On the dashboard.
    Bobble,
    /// From tires that slide.
    Smoke,
    /// How a car gets to the grid.
    Entrance,
    /// Speakers that play along with the music.
    Sound,
    /// These two are parts of the driver.
    Clothes,
    Glasses,
    Moves,
    /// To ride, and not to wear: see `BIKES`.
    Bikes,
}

impl Shelf {
    /// These go on the driver, who has a stage of their own.
    pub fn on_driver(self) -> bool {
        matches!(self, Shelf::Clothes | Shelf::Glasses | Shelf::Moves)
    }

    pub fn aisle(self) -> Aisle {
        match self {
            Shelf::Paint | Shelf::Finish | Shelf::Stripes | Shelf::Wheels | Shelf::Glow | Shelf::Plate => Aisle::Car,
            Shelf::Horn | Shelf::Sound | Shelf::Bobble | Shelf::Buddy | Shelf::Smoke | Shelf::Entrance => Aisle::Extras,
            Shelf::Clothes | Shelf::Glasses | Shelf::Moves => Aisle::Driver,
            Shelf::Ball | Shelf::Trail | Shelf::Blast => Aisle::Ball,
            Shelf::Bikes => Aisle::Bikes,
        }
    }

    /// In the order of the shop.
    pub const ALL: [Shelf; 19] = [
        Shelf::Paint,
        Shelf::Finish,
        Shelf::Stripes,
        Shelf::Wheels,
        Shelf::Glow,
        Shelf::Plate,
        Shelf::Horn,
        Shelf::Sound,
        Shelf::Bobble,
        Shelf::Buddy,
        Shelf::Smoke,
        Shelf::Entrance,
        Shelf::Clothes,
        Shelf::Glasses,
        Shelf::Moves,
        Shelf::Ball,
        Shelf::Trail,
        Shelf::Blast,
        Shelf::Bikes,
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
        Shelf::Blast,
        Shelf::Buddy,
        Shelf::Bobble,
        Shelf::Smoke,
        Shelf::Entrance,
        Shelf::Sound,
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
            Shelf::Glasses => "Glasses",
            Shelf::Moves => "Dances",
            Shelf::Horn => "Horn",
            Shelf::Blast => "Hole show",
            Shelf::Buddy => "Roof",
            Shelf::Bobble => "Dash",
            Shelf::Smoke => "Tire smoke",
            Shelf::Entrance => "Entrance",
            Shelf::Sound => "Sound",
            Shelf::Bikes => "Bikes",
        }
    }

    pub fn items(self) -> impl Iterator<Item = &'static Item> {
        ITEMS.iter().filter(move |i| i.shelf() == self)
    }
}

#[derive(Clone, Copy)]
pub enum Make {
    Paint(Rgb),
    /// Paint that moves by itself, drawn by `ink.wesl`, and the plain color that comes closest to it.
    Living(Rgb, Surface),
    /// Plain paint that they mix themselves, see `menu::dial`.
    Own,
    /// Both of these work on the painted parts of a finished car.
    Finish(fn(&mut Painter)),
    Stripes(fn(&mut Painter)),
    /// One wheel from its radius and half its width, lying down with its outside up.
    Wheels(fn(f32, f32) -> crate::art::Shape),
    /// The same for three of them, and then the front left one, which is another.
    WheelsButOne(fn(f32, f32) -> crate::art::Shape, fn(f32, f32) -> crate::art::Shape),
    /// Colors that take turns around the car.
    Glow(&'static [Rgb]),
    Plate(PlateLook),
    /// The color of the mark in this direction from the middle of the ball, if there is one.
    /// Gets the color of the ball too, which has to stay the most of it.
    Ball(fn(&mut crate::art::Shape, Rgb)),
    /// One piece of the trail: which one, and the color of the ball. About 1 in size.
    Trail(fn(usize, Rgb) -> crate::art::Shape),
    /// A place in `audio::horn::BOUGHT`.
    Horn(usize),
    /// All of these move. See `epic`.
    Blast(&'static Blast),
    Buddy(&'static Doll),
    Bobble(&'static Doll),
    Smoke(Smoke),
    Entrance(&'static Entrance),
    Sound(Sound),
    /// The key of a part in `people::parts`.
    Part(Slot, &'static str),
}

/// What the garage asks for a car, in style points. Everything else in there is free from the start
/// or can only be stolen.
pub fn price(car: CarKind) -> Option<u32> {
    match car {
        CarKind::Cruiser => Some(12_000),
        CarKind::DirtBike => Some(20_000),
        CarKind::Rocket => Some(40_000),
        _ => None,
    }
}

/// The bikes with a price, the cheapest first.
pub const BIKES: [CarKind; 3] = [CarKind::Cruiser, CarKind::DirtBike, CarKind::Rocket];

/// What is being tried, by what `Settings::trial` calls it.
pub fn tried(key: &str) -> Option<&'static str> {
    find(key).map(|i| i.name).or_else(|| Some(BIKES.into_iter().find(|b| crate::settings::car_key(*b) == key)?.spec().name))
}

pub struct Item {
    /// As written in the settings file. Never change these.
    pub key: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    /// In style points. The bot makes about 2,000 in a round, from 600 to 6,000 depending on
    /// the car and the road, and people who slide past traffic make more. 0 is not for sale:
    /// `feats` says how to get it.
    pub price: u32,
    pub make: Make,
}

impl Item {
    pub fn shelf(&self) -> Shelf {
        match self.make {
            Make::Paint(_) | Make::Living(..) | Make::Own => Shelf::Paint,
            Make::Finish(_) => Shelf::Finish,
            Make::Stripes(_) => Shelf::Stripes,
            Make::Wheels(_) | Make::WheelsButOne(..) => Shelf::Wheels,
            Make::Glow(_) => Shelf::Glow,
            Make::Plate(_) => Shelf::Plate,
            Make::Ball(_) => Shelf::Ball,
            Make::Trail(_) => Shelf::Trail,
            Make::Horn(_) => Shelf::Horn,
            Make::Blast(_) => Shelf::Blast,
            Make::Buddy(_) => Shelf::Buddy,
            Make::Bobble(_) => Shelf::Bobble,
            Make::Smoke(_) => Shelf::Smoke,
            Make::Entrance(_) => Shelf::Entrance,
            Make::Sound(_) => Shelf::Sound,
            Make::Part(Slot::Glasses, _) => Shelf::Glasses,
            Make::Part(Slot::Celebration, _) => Shelf::Moves,
            Make::Part(..) => Shelf::Clothes,
        }
    }

    /// The car that somebody has to have won before they can buy this: whose idea it was.
    pub fn after(&self) -> Option<CarKind> {
        matches!(self.make, Make::Sound(Sound::Bass(_))).then_some(CarKind::ShotCaller)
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

/// Not for sale, only for those who have done something. See `feats::FEATS`.
const fn earned(key: &'static str, name: &'static str, make: Make, blurb: &'static str) -> Item {
    Item { key, name, blurb, price: 0, make }
}

/// Red is only for tail lights and hot pink only for the ball, so neither is for sale.
/// Only add new ones after the last of their shelf: their place there is what is sent.
pub static ITEMS: [Item; 135] = [
    item("midnight", "Midnight", 1_000, Make::Paint(0x2A2F63), "The color of the last hole of the day"),
    item("mint", "Peppermint", 1_000, Make::Paint(0x9FE0C4), "Fresh, and so are you"),
    item("lilac", "Lilac", 1_500, Make::Paint(0xB99AE0), "Not pink. We checked"),
    item("lime", "Radioactive lime", 2_250, Make::Paint(0xB6E03A), "Can be seen from the next course"),
    earned("gold", "Trophy gold", Make::Paint(0xE3A92B), "For those who have won, or would like to look it"),
    item("paint_galaxy", "Galaxy", 60_000, Make::Living(0x3B2F87, Surface::Galaxy), "Stars drift by. Some of them are older than your driving"),
    item("paint_lava", "Lava", 70_000, Make::Living(0x55303B, Surface::Lava), "The cracks glow. Do not lean on it"),
    item("paint_chrome", "Liquid chrome", 80_000, Make::Living(0xB4BFD3, Surface::Chrome), "Never quite sets, and never needs a wash"),
    earned("paint_midas", "The Midas car", Make::Living(0xE9AE2F, Surface::Gold), "Solid gold. Whatever it nearly touches turns to gold too"),
    item(WHEEL, "Your own color", 5_750, Make::Own, "Any plain color, for every car and all of your clothes"),

    item("matte", "Matte", 1_250, Make::Finish(trim::matte), "No shine at all, like a chalkboard"),
    item("two_tone", "Two-tone", 1_750, Make::Finish(trim::two_tone), "Two colors for the price of one"),
    item("dusk", "Into the dusk", 3_000, Make::Finish(trim::dusk), "Darker and darker towards the back"),
    item("halftone", "Hot off the press", 4_000, Make::Finish(trim::halftone), "Printed dots that get bigger towards the back"),
    earned("pearl", "Pearl", Make::Finish(trim::pearl), "Another color from every side"),

    item("swoosh", "Go-faster stripe", 1_250, Make::Stripes(trim::swoosh), "Does not make you go faster"),
    earned("number", "Number one", Make::Stripes(trim::number), "Everybody else is number two"),
    item("argyle_car", "Argyle", 2_250, Make::Stripes(trim::argyle), "A golf sweater for your car"),
    item("checks_car", "Finish line", 2_500, Make::Stripes(trim::checks), "A checkered tail. You are already there"),
    item("flames", "Hot rod flames", 3_500, Make::Stripes(trim::flames), "Runs on barbecue sauce"),
    item("cow", "Dairy cow", 3_500, Make::Stripes(trim::cow), "Moo"),
    earned("shark", "Land shark", Make::Stripes(trim::shark), "Traffic is only krill"),

    item("whitewall", "Whitewalls", 1_500, Make::Wheels(trim::whitewall), "For a slow drive to the club house"),
    item("golden", "Gold spokes", 3_500, Make::Wheels(trim::golden), "Eight of them on every wheel"),
    item("turbofan", "Turbofans", 3_500, Make::Wheels(trim::turbofan), "Flat covers from long races at night"),
    item("citrus", "Orange slices", 2_500, Make::Wheels(trim::citrus), "Freshly squeezed around every bend"),
    earned("donut", "Donuts", Make::Wheels(trim::donut), "With sprinkles. Do not lick"),
    item("poke", "Long irons", 14_000, Make::Wheels(trim::poke), "Wires that arrive before you do. Houston style, mind the curb"),
    item("cup", "The Cup", 4_500, Make::Wheels(trim::cup), "Deep dish. The hole is further in than you think"),
    item("nets", "Range Nets", 4_000, Make::Wheels(trim::nets), "Fine gold mesh in a polished rim. Stops balls, not stares"),
    item("five_spoke", "Five Spoke", 3_000, Make::Wheels(trim::five_spoke), "A classic. One spoke for every excuse"),
    item("hubcaps", "Three Out of Four", 1_250, Make::WheelsButOne(trim::capped, trim::uncapped), "Plain steel with hubcaps. We are still looking for the last one"),

    item("glow_teal", "Lagoon glow", 2_500, Make::Glow(&[0x25E0D0]), "The street lights up under you"),
    item("glow_amber", "Lantern glow", 2_500, Make::Glow(&[0xFFB52E]), "Warm, like a street cafe"),
    item("glow_lime", "Reactor glow", 2_500, Make::Glow(&[0xA8F03C]), "Perfectly safe"),
    item("glow_violet", "Night club glow", 3_750, Make::Glow(&[0x8A62FF]), "Your name is on the list"),
    item("glow_disco", "Disco floor", 8_000, Make::Glow(&[0x25E0D0, 0xFFB52E, 0x8A62FF, 0xA8F03C]), "All of them at once"),

    item("plate_night", "Black and amber", 750, Make::Plate(PlateLook { base: 0x241D3A, ink: 0xF5B82E, rim: 0xF5B82E, screws: Some(trim::SCREW), margin: 0.0, lift: 0.0, extra: |_| {} }), "Like the old days"),
    item("plate_green", "Fairway", 750, Make::Plate(PlateLook { base: 0x2F6B55, ink: 0xFBEBCF, rim: 0xFBEBCF, screws: Some(trim::SCREW), margin: 0.09, lift: 0.006, extra: trim::flag }), "With a flag on the green"),
    item("plate_europe", "Continental", 1_000, Make::Plate(PlateLook { base: 0xFBEBCF, ink: 0x241D3A, rim: 0xE2D3BC, screws: None, margin: 0.075, lift: 0.0, extra: trim::continental }), "Drives on the right, mostly"),
    item("plate_sunset", "Sunset state", 1_250, Make::Plate(PlateLook { base: 0xF7C873, ink: 0x3A2A5E, rim: 0xE0A04E, screws: Some(trim::SCREW), margin: 0.0, lift: 0.008, extra: trim::sunset }), "Wish you were here"),
    item("plate_gold", "Gold bar", 3_000, Make::Plate(PlateLook { base: 0xF0BE3C, ink: 0x5A3A12, rim: 0xFFDF85, screws: None, margin: 0.0, lift: 0.0, extra: trim::bolts }), "999.9 fine"),

    item("ball_dimples", "Dimples", 1_000, Make::Ball(trim::dimples), "A proper golf ball at last"),
    item("ball_stars", "Stars", 1_750, Make::Ball(|m, ball| trim::marked(m, ball, trim::stars)), "Cream stars all around"),
    item("ball_swirl", "Lollipop", 2_250, Make::Ball(trim::swirl), "Watch it spin"),
    item("ball_smile", "Smile", 3_000, Make::Ball(|m, ball| trim::marked(m, ball, trim::smile)), "Happy to be hit"),
    item("ball_eight", "Eight ball", 3_000, Make::Ball(|m, ball| trim::marked(m, ball, trim::eight)), "Wrong table, right attitude"),
    item("ball_comet", "Comet", 40_000, Make::Ball(|m, ball| trim::marked(m, ball, trim::comet)), "Burns brighter and longer the harder you hit it"),
    item("ball_disco", "Disco ball", 50_000, Make::Ball(trim::disco), "The whole road is a dance floor"),
    earned("ball_ace", "The ace", Make::Ball(|m, ball| trim::marked(m, ball, trim::ace)), "It knows the way by now"),

    item("trail_stars", "Falling stars", 2_000, Make::Trail(trim::trail_stars), "Make a wish and brake"),
    item("trail_rings", "Smoke rings", 2_000, Make::Trail(trim::trail_rings), "Blown by a very fast ball"),
    item("trail_confetti", "Confetti", 3_000, Make::Trail(trim::trail_confetti), "Every shot is a party"),
    earned("trail_ducks", "Ducklings", Make::Trail(trim::trail_ducks), "They think it is their mother"),

    item("horn_duck", "Slide whistle", 1_000, Make::Horn(0), "What goes up"),
    item("horn_train", "Freight train", 2_250, Make::Horn(1), "Two miles long and not stopping"),
    item("horn_cucaracha", "La Cucaracha", 3_000, Make::Horn(2), "Always plays to the end"),
    item("horn_fanfare", "Royal fanfare", 3_000, Make::Horn(3), "Make way, make way"),
    item("horn_goat", "Level up", 1_250, Make::Horn(4), "No actual levels included"),
    item("horn_hype", "DJ air horn", 4_500, Make::Horn(5), "Everything is a big moment now"),
    item("horn_trombone", "Sad trombone", 2_750, Make::Horn(6), "Best heard right after somebody else's mistake"),
    item("horn_ahooga", "Ahooga", 2_000, Make::Horn(7), "Older than the road"),
    item("horn_buzzer", "Wrong answer", 2_000, Make::Horn(8), "We are sorry, that is not correct"),
    item("horn_bell", "Bicycle bell", 1_500, Make::Horn(9), "Excuse me, says the truck"),
    item("horn_cow", "Cow", 1_500, Make::Horn(10), "Outstanding in her field"),
    item("horn_doorbell", "Doorbell", 750, Make::Horn(11), "Somebody is at the bumper"),
    item("horn_chimes", "Ice cream chimes", 1_000, Make::Horn(12), "Everybody will be so disappointed"),
    item("horn_steel_drum", "Steel drum", 1_000, Make::Horn(13), "Five o'clock at every red light"),
    item("horn_foghorn", "Foghorn", 1_250, Make::Horn(14), "Land ahoy, change lanes"),
    item("horn_ufo", "Flying saucer", 1_250, Make::Horn(15), "Take me to your dealer"),

    item("blast_fireworks", "Fireworks", 25_000, Make::Blast(&blasts::FIREWORKS), "The ball rides the last rocket, and floats home"),
    item("blast_coins", "Jackpot", 35_000, Make::Blast(&blasts::GEYSER), "The hole pays out, and pays out"),
    item("blast_ufo", "Abduction", 45_000, Make::Blast(&blasts::UFO), "They come in peace, for your ball"),
    earned("blast_kraken", "The Kraken", Make::Blast(&blasts::KRAKEN), "It lives down there, and it likes rubber"),

    item("buddy_hotdog", "Frank the hot dog", 35_000, Make::Buddy(&buddies::HOT_DOG), "Dances with everything on it"),
    item("buddy_rex", "Party rex", 42_000, Make::Buddy(&buddies::T_REX), "Can't clap. Does it anyway"),
    item("buddy_penguin", "Penguin caddie", 50_000, Make::Buddy(&buddies::PENGUIN), "Goes down on its belly when you go fast"),

    item("smoke_lagoon", "Lagoon smoke", 28_000, Make::Smoke(Smoke { color: Some(0x35C9BE), dragon: false }), "Sideways, in teal"),
    item("smoke_grape", "Grape smoke", 28_000, Make::Smoke(Smoke { color: Some(0x9A72E8), dragon: false }), "Smells of soda"),
    item("smoke_mustard", "Mustard smoke", 28_000, Make::Smoke(Smoke { color: Some(0xF2B63A), dragon: false }), "Goes well with a hot dog on the roof"),
    item("smoke_paint", "House smoke", 34_000, Make::Smoke(Smoke { color: None, dragon: false }), "Always in the color of your car"),
    item("smoke_dragon", "Dragon smoke", 75_000, Make::Smoke(Smoke { color: Some(0x4FBF8B), dragon: true }), "Hold the slide, and something wakes up in there"),

    item("enter_heli", "Air delivery", 55_000, Make::Entrance(&entrance::HELICOPTER), "Lowered onto the grid. Sign here, please"),
    item("enter_bats", "Out of the bats", 60_000, Make::Entrance(&entrance::BATS), "A cloud of them, and then a car"),
    item("enter_lift", "Stage lift", 65_000, Make::Entrance(&entrance::LIFT), "Up through the road, with steam and lights"),

    item("sound_caller", "The Caller's box", 30_000, Make::Sound(Sound::Bass(Wood { wood: 0x3A2F55, ring: 0xF0BE3C, cone: 0x5B4C7C })), "Your music, only deeper. Whoever is near feels it too"),
    item("sound_walnut", "Basement hi-fi", 36_000, Make::Sound(Sound::Bass(Wood { wood: 0x8A5532, ring: 0xF6EBD9, cone: 0xD9A15C })), "Borrowed from somebody's father, and very loud"),
    item("sound_horns", "Loudspeaker", 15_000, Make::Sound(Sound::Horns), "Everybody near the road hears what you say. On the wheel of emotes"),

    item("bobble_dog", "Nodding dog", 8_000, Make::Bobble(&bobbles::DOG), "Agrees with every one of your shots"),
    item("bobble_hula", "Hula pineapple", 10_000, Make::Bobble(&bobbles::HULA), "Plays the ukulele through every bend"),
    item("bobble_flag", "Cut counter", 12_000, Make::Bobble(&bobbles::FLAG), "The number is how many times you cut up traffic"),
    earned("bobble_golfer", "Tiny golfer", Make::Bobble(&bobbles::GOLFER), "Swings when you do, and watches it go"),
    item("bobble_goat", "Screaming goat", 20_000, Make::Bobble(&bobbles::GOAT), "Nods with the speed. Screams at close ones"),
    item("bobble_me", "Mini you", 40_000, Make::Bobble(&bobbles::MINI_ME), "Wears whatever you wear"),
    earned("bobble_rival", "Sore loser", Make::Bobble(&bobbles::RIVAL), "The last player you beat, and their weather"),

    item("hat_top", "Top hat", 1_250, Make::Part(Slot::Hat, "top_hat"), "For the opera, or the ninth hole"),
    item("hat_propeller", "Propeller cap", 1_750, Make::Part(Slot::Hat, "propeller"), "No, it does not fly"),
    earned("hat_cone", "Traffic cone", Make::Part(Slot::Hat, "cone"), "Souvenir of a good evening"),
    item("hat_green", "Hole in one", 4_000, Make::Part(Slot::Hat, "green"), "A whole green on your head, flag and all"),
    item("hair_mohawk", "Mohawk", 2_500, Make::Part(Slot::Hair, "mohawk"), "Takes an hour every morning"),
    item("hat_peaked", "Peaked cap", 2_250, Make::Part(Slot::Hat, "peaked"), "The badge is a ball on a tee"),
    item("hat_ski_mask", "Ski mask", 2_000, Make::Part(Slot::Hat, "ski_mask"), "There is no snow for miles"),
    item("eyes_three_d", "3D glasses", 500, Make::Part(Slot::Glasses, "three_d"), "The road was in 3D all along"),
    item("eyes_huge", "Way too big", 1_500, Make::Part(Slot::Glasses, "huge"), "Room for two more eyes in there"),
    item("eyes_hearts", "Heart eyes", 2_500, Make::Part(Slot::Glasses, "hearts"), "You really love this game"),
    item("eyes_monocle", "Monocle", 3_000, Make::Part(Slot::Glasses, "monocle"), "I say, what a splendid pileup"),
    item("eyes_shutters", "Shutters", 3_500, Make::Part(Slot::Glasses, "shutters"), "Can't see a thing. Looks great"),
    item("eyes_stars", "Star power", 4_500, Make::Part(Slot::Glasses, "stars"), "No autographs while driving"),
    earned("eyes_disguise", "Clever disguise", Make::Part(Slot::Glasses, "disguise"), "Nobody will ever know"),
    earned("eyes_shield", "Speed shield", Make::Part(Slot::Glasses, "shield"), "One lens from ear to ear. No faster, sorry"),
    item("eyes_pixels", "Eight bits", 9_000, Make::Part(Slot::Glasses, "pixels"), "Slides onto your nose after a very good line"),
    item("eyes_hypno", "Hypnosis", 26_000, Make::Part(Slot::Glasses, "hypno"), "They turn with the music. You want to let me win"),
    item("eyes_loud", "Loud shades", 34_000, Make::Part(Slot::Glasses, "loud"), "Dance to the music, and jump at a close one"),
    item("top_racer", "Racing suit", 2_250, Make::Part(Slot::Top, "racer"), "The top half is the fast half"),
    item("top_robe", "Bathrobe", 2_750, Make::Part(Slot::Top, "robe"), "Up early, dressed late"),
    item("top_leather", "Leather jacket", 3_500, Make::Part(Slot::Top, "leather"), "Has never been closed"),
    item("top_uniform", "Uniform shirt", 2_250, Make::Part(Slot::Top, "uniform"), "Two pockets, one for the pencil"),
    item("bottoms_torn", "Torn jeans", 1_750, Make::Part(Slot::Bottoms, "torn"), "They cost more with the holes"),
    item("bottoms_uniform", "Uniform trousers", 1_750, Make::Part(Slot::Bottoms, "uniform"), "Ironed by the book"),
    item("shoes_bunny", "Bunny slippers", 2_000, Make::Part(Slot::Shoes, "bunny"), "Good grip on every pedal"),
    item("shoes_tall", "Tall boots", 2_500, Make::Part(Slot::Shoes, "tall"), "Allow ten minutes for the laces"),

    item("move_robot", "The robot", 1_500, Make::Part(Slot::Celebration, "robot"), "Does. Not. Compute."),
    item("move_chicken", "The chicken", 2_250, Make::Part(Slot::Celebration, "chicken"), "Weddings will never be the same"),
    item("move_guitar", "Air guitar", 3_000, Make::Part(Slot::Celebration, "guitar"), "The solo has eleven minutes"),
    item("move_moonwalk", "Backwards walk", 4_500, Make::Part(Slot::Celebration, "moonwalk"), "Looks forward, goes back"),
    item("move_tube", "Tube man", 9_000, Make::Part(Slot::Celebration, "tube_man"), "Full of hot air until somebody trips over the fan"),
    item("move_switch", "The switch-up", 12_000, Make::Part(Slot::Celebration, "switch_up"), "Everybody at school can do it by now"),
    item("move_smooth", "Too smooth", 14_000, Make::Part(Slot::Celebration, "too_smooth"), "There was some dust on that shoulder"),
    item("move_barbecue", "Barbecue dad", 16_000, Make::Part(Slot::Celebration, "barbecue"), "Flip, flip, smoke in the eyes, and who's hungry?"),
    item("move_wave", "The wave", 18_000, Make::Part(Slot::Celebration, "wave"), "In at one hand, out at the other, and back"),
    item("move_faint", "The faint", 20_000, Make::Part(Slot::Celebration, "faint"), "It is all too much. Checks if you are looking"),
    earned("move_feet", "Quick feet", Make::Part(Slot::Celebration, "quick_feet"), "Runs very hard and stays right here"),
    earned("move_swing", "The perfect swing", Make::Part(Slot::Celebration, "perfect_swing"), "The first half of it is lovely"),
    item("move_star", "Main character", 42_000, Make::Part(Slot::Celebration, "main_character"), "Walk, spin, look. Brings its own dance floor"),
    item("move_worm", "The worm", 50_000, Make::Part(Slot::Celebration, "worm"), "All the way down, on a dance floor of its own"),
];

/// The wheel to mix colors on. It costs as much as all plain paints together, and comes with them.
const WHEEL: &str = "color_wheel";

pub fn wheel() -> &'static Item {
    find(WHEEL).expect("it is in the list")
}

/// `409AA4`.
pub fn read_color(hex: &str) -> Option<Rgb> {
    Rgb::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 6)
}

/// The paint that somebody mixed, in the list of what a car has on: `mix_409AA4`.
pub fn read_mix(word: &str) -> Option<Rgb> {
    word.strip_prefix("mix_").and_then(read_color).map(dye::allowed)
}

pub fn find(key: &str) -> Option<&'static Item> {
    ITEMS.iter().find(|i| i.key == key)
}

/// The item that sells this part of a driver. Most parts are free and have none.
pub fn sells(slot: Slot, part: u8) -> Option<&'static Item> {
    let key = slot.parts().get(part as usize)?.key;
    ITEMS.iter().find(|i| matches!(i.make, Make::Part(s, k) if s == slot && k == key))
}

/// What `Tune` is called in the settings file.
const HEIGHTS: [&str; 4] = ["", "tune_low", "tune_slammed", "tune_lifted"];
const CAMBERS: [&str; 3] = ["", "tune_leans", "tune_leans_lots"];
/// In the order of `sim::Tires`.
const TIRES: [&str; 4] = ["", "tires_slick", "tires_drift", "tires_offroad"];

const WORN: usize = 15;
/// The size of a `Wear` on the network: those shelves that every version of the game knows, and
/// those that came later, which go behind everything else. See `net::client`.
pub const BYTES: usize = 12;
pub const LATER: usize = WORN - BYTES;

/// What a car, a ball and a horn have on: for each shelf 0 for the usual, or the place of
/// the item there plus one. And the paint that they mixed last, which stays there while they have on another, and how the car
/// stands and what it is on, which costs nothing and is on no shelf.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Wear([u8; WORN], Option<Rgb>, Tune);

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

    /// The first `BYTES` of it, and the rest.
    pub fn bytes(&self) -> (&[u8], &[u8]) {
        self.0.split_at(BYTES)
    }

    pub fn tune(&self) -> Tune {
        self.2
    }

    /// The same, but standing like that.
    pub fn tuned(self, tune: Tune) -> Self {
        Self(self.0, self.1, tune.clamped())
    }

    pub fn on(&self, shelf: Shelf) -> Option<&'static Item> {
        let at = Shelf::WORN.iter().position(|s| *s == shelf)?;
        shelf.items().nth((self.0[at] as usize).checked_sub(1)?)
    }

    /// The paint that they mixed, if that is what is on.
    pub fn mixed(&self) -> Option<Rgb> {
        // A soft blue until they have mixed one.
        self.on(Shelf::Paint).filter(|i| i.key == WHEEL).map(|_| self.1.unwrap_or(0x4A8FA8))
    }

    /// The last one, on or not.
    pub fn own(&self) -> Option<Rgb> {
        self.1
    }

    pub fn keep(&mut self, color: Rgb) {
        self.1 = Some(color);
    }

    pub fn mix(&mut self, color: Rgb) {
        self.keep(color);
        self.put(Shelf::Paint, Some(wheel()));
    }

    /// For others: the paint that they mixed. Nobody hears of one that isn't on.
    pub fn dyes(&self) -> Dyes {
        let mut dyes = Dyes::default();
        self.mixed().into_iter().for_each(|c| dyes.put(0, c));
        dyes
    }

    pub fn with_dyes(mut self, dyes: &Dyes) -> Self {
        self.1 = dyes.get(0).map(dye::allowed);
        self
    }

    /// Something else on a shelf, or the usual again.
    fn put(&mut self, shelf: Shelf, item: Option<&'static Item>) {
        let Some(at) = Shelf::WORN.iter().position(|s| *s == shelf) else { return };
        let place = item.and_then(|item| shelf.items().position(|i| i.key == item.key));
        self.0[at] = place.map_or(0, |p| p as u8 + 1);
    }

    /// Only what changes how the car looks.
    pub fn of_car(mut self) -> Self {
        for shelf in [Shelf::Ball, Shelf::Trail, Shelf::Horn, Shelf::Blast, Shelf::Buddy, Shelf::Bobble, Shelf::Smoke, Shelf::Entrance] {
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

    /// Only what is on the shelves of these aisles.
    fn of_aisles(mut self, takes: impl Fn(Aisle) -> bool) -> Self {
        for (it, shelf) in self.0.iter_mut().zip(Shelf::WORN) {
            if !takes(shelf.aisle()) {
                *it = 0;
            }
        }
        if !takes(Aisle::Car) {
            (self.1, self.2) = (None, Tune::default());
        }
        self
    }

    /// The number of a bought horn plus one, or 0.
    pub fn horn(&self) -> u8 {
        match self.on(Shelf::Horn).map(|i| i.make) {
            Some(Make::Horn(which)) => which as u8 + 1,
            _ => 0,
        }
    }

    pub fn blast(&self) -> Option<&'static Blast> {
        match self.on(Shelf::Blast)?.make {
            Make::Blast(it) => Some(it),
            _ => None,
        }
    }

    pub fn buddy(&self) -> Option<&'static Doll> {
        match self.on(Shelf::Buddy)?.make {
            Make::Buddy(it) => Some(it),
            _ => None,
        }
    }

    pub fn bobble(&self) -> Option<&'static Doll> {
        match self.on(Shelf::Bobble)?.make {
            Make::Bobble(it) => Some(it),
            _ => None,
        }
    }

    pub fn smoke(&self) -> Option<Smoke> {
        match self.on(Shelf::Smoke)?.make {
            Make::Smoke(it) => Some(it),
            _ => None,
        }
    }

    pub fn entrance(&self) -> Option<&'static Entrance> {
        match self.on(Shelf::Entrance)?.make {
            Make::Entrance(it) => Some(it),
            _ => None,
        }
    }

    pub fn sound(&self) -> Option<Sound> {
        match self.on(Shelf::Sound)?.make {
            Make::Sound(it) => Some(it),
            _ => None,
        }
    }

    /// Whether this is the thing of that name.
    pub fn has(&self, key: &str) -> bool {
        find(key).is_some_and(|item| self.on(item.shelf()).is_some_and(|i| i.key == item.key))
    }

    /// For the settings file.
    pub fn to_text(self) -> String {
        let stands = [HEIGHTS[usize::from(self.2.height)], CAMBERS[usize::from(self.2.camber)], TIRES[self.2.tires() as usize]].into_iter().filter(|key| !key.is_empty());
        let keys = Shelf::WORN.iter().filter_map(|s| self.on(*s)).map(|i| i.key.to_string());
        keys.chain(self.1.map(|c| format!("mix_{c:06X}"))).chain(stands.map(String::from)).collect::<Vec<_>>().join(" ")
    }

    /// Unknown names are left out.
    pub fn from_text(text: &str) -> Self {
        let mut it = Self::default();
        for item in text.split_whitespace().filter_map(find) {
            it.put(item.shelf(), Some(item));
        }
        it.1 = text.split_whitespace().find_map(read_mix);
        let step = |keys: &[&str]| (1..keys.len()).rfind(|i| text.split_whitespace().any(|k| k == keys[*i])).unwrap_or(0) as u8;
        it.tuned(Tune { height: step(&HEIGHTS), camber: step(&CAMBERS), tires: step(&TIRES) })
    }
}

/// What everything of a player's has on. Each car and bike of the garage remembers its own, and what is on the ball
/// goes along from one to the other.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Looks {
    /// In the order of `GARAGE`.
    cars: [Wear; CarKind::GARAGE.len()],
    ball: Wear,
}

impl Looks {
    /// Both together. A car that is only ever borrowed has nothing on.
    pub fn of(&self, car: CarKind) -> Wear {
        let mut wear = car.spot().map_or(Wear::default(), |i| self.cars[i]);
        for (to, from) in wear.0.iter_mut().zip(self.ball.0) {
            *to = (*to).max(from);
        }
        wear.2 = wear.2.on(car);
        wear
    }

    /// Puts it on this car, and what is for the ball on the ball.
    pub fn put(&mut self, car: CarKind, wear: Wear) {
        if let Some(i) = car.spot() {
            self.cars[i] = wear.of_aisles(|a| a != Aisle::Ball);
        }
        self.put_on_ball(wear);
    }

    pub fn put_on_ball(&mut self, wear: Wear) {
        self.ball = wear.of_aisles(|a| a == Aisle::Ball);
    }

    /// Those that aren't as they came from the factory, and what they have on.
    pub fn cars(&self) -> impl Iterator<Item = (CarKind, Wear)> {
        CarKind::GARAGE.into_iter().zip(self.cars).filter(|(_, wear)| *wear != Wear::default())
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
        if !owns(wheel()) {
            self.driver = self.driver.without_own_colors();
        }
    }
}

/// Whether this can be the key of something, also of something that this version doesn't know.
pub fn is_key(key: &str) -> bool {
    let fits = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    (1..=32).contains(&key.len()) && key.chars().all(fits)
}

/// Keys of bought things may come from a newer version of the game. They are kept, so
/// that nobody loses what they paid for by playing an older one.
pub fn read_bought(text: &str) -> Vec<String> {
    let mut bought: Vec<String> = Vec::new();
    for key in text.split_whitespace().filter(|k| is_key(k)).take(500) {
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

    fn all(wear: Wear) -> Vec<u8> {
        let (first, later) = wear.bytes();
        [first, later].concat()
    }

    #[test]
    fn whatever_arrives_is_safe_to_draw() {
        for bytes in [&[][..], &[255; 40], &[0; 3], &[1, 200, 1]] {
            let wear = Wear::from_bytes(bytes);
            assert_eq!(Wear::from_bytes(&all(wear)), wear);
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
                assert_eq!(Wear::from_bytes(&all(wear)), wear);
                assert_eq!(Wear::from_text(&wear.to_text()), wear);
                assert_eq!(all(wear).into_iter().max(), Some(i as u8 + 1));
            }
        }
        assert!(2 * crate::people::BYTES + crate::plate::LENGTH + 1 + WORN <= protocol::MAX_LOOK);
        // Older versions take any more bytes than this for somebody's rival.
        assert!(LATER < crate::people::BYTES);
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
        // Two things with the same key would come for the price of one, or not at all.
        let mut s = Settings { style_points: u32::MAX, ..default() };
        let sound = find("sound_caller").unwrap();
        assert!(!s.buy(sound), "before the car it comes from");
        s.unlock(CarKind::ShotCaller);
        assert!(ITEMS.iter().filter(|i| i.price > 0).all(|i| s.buy(i)));
        assert_eq!(read_bought(&s.bought.join(" ")), s.bought);
    }

    /// It is paid once, and what somebody has paid for a plain paint isn't paid again.
    #[test]
    fn the_color_wheel_is_paid_once_and_comes_with_the_plain_paints() {
        let plain = ["midnight", "mint", "lilac", "lime"].map(|key| find(key).unwrap());
        assert_eq!(plain.iter().map(|i| i.price).sum::<u32>(), wheel().price);
        let mut s = Settings { style_points: 10_000, ..default() };
        assert!(s.buy(plain[1]) && s.buy(wheel()) && !s.buy(wheel()));
        assert_eq!(s.style_points, 10_000 - wheel().price);
        assert!(plain.iter().all(|i| s.has(i) && !s.buy(i)) && !s.has(find("gold").unwrap()));
        let mut s = Settings { style_points: wheel().price - 1, ..default() };
        assert!(!s.buy(wheel()) && s.style_points == wheel().price - 1, "one point short");
    }

    /// Whoever types colors into the file gets neither one that is taken nor any without the wheel.
    #[test]
    fn own_colors_are_kept_and_need_the_wheel() {
        const COLOR: Rgb = 0x409AA4;
        let mut s = Settings { bought: vec![WHEEL.into()], ..default() };
        let mut outfit = s.outfit();
        outfit.wear.mix(COLOR);
        outfit.driver.dye(Slot::Top, 1, COLOR);
        s.set_outfit(outfit);
        let saved = |wear: Wear, driver: &Character| (Wear::from_text(&wear.to_text()), Character::from_text(&driver.to_text()));
        assert_eq!(saved(outfit.wear, &outfit.driver), (outfit.wear, outfit.driver));
        s.clamp();
        assert!(s.outfit() == outfit && outfit.wear.mixed() == Some(COLOR) && outfit.driver.paint(Slot::Top, 1) == COLOR);
        s.bought.clear();
        s.clamp();
        assert!(s.outfit().wear.mixed().is_none() && s.driver.pick(Slot::Top).own == [None; 2]);
        // It is still there for the day they buy it.
        assert_eq!(s.outfit().wear.own(), Some(COLOR));
        let red = Wear::from_text("color_wheel mix_F0202A").mixed().unwrap();
        assert!(dye::is_allowed(red) && !dye::is_allowed(0xF0202A));
        let red = Character::from_text("voice=gus; top=polo:#F0202A/cream").paint(Slot::Top, 0);
        assert!(dye::is_allowed(red));
    }
}
