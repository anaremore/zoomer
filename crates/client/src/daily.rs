//! Today's drive: one course, car, weather and traffic a day, the same for everybody.
//!
//! What it is follows from the date alone, so nobody has to be asked. The boards are those of
//! the week, as for any other round.

use identity::{
    boards::{Week, week_of},
    digest_of,
};
use sim::{CarKind, Forecast, Harm, Mode, Road};

use crate::settings::MatchSetup;

/// Whether the main menu leads there. Not yet: it is for many players, and wants a winner of the day.
pub const OPEN: bool = false;
const DAY: u64 = 24 * 60 * 60;
/// Style points for the first finish of a day, at any place and in any time.
pub const BONUS: f32 = 500.0;
/// Seconds that a start waits for this week's traffic.
pub const PATIENCE: f32 = 3.0;

#[derive(Debug, PartialEq)]
pub struct Card {
    pub name: &'static str,
    /// Something dry about it.
    pub line: &'static str,
    pub mode: Mode,
    /// Lent to whoever doesn't own it.
    pub car: CarKind,
    /// Index into `SPACINGS`, and never the empty road.
    pub density: u8,
    pub rain: bool,
}

const LIGHT: u8 = 0;
const MEDIUM: u8 = 1;
const HEAVY: u8 = 2;

const fn golf(name: &'static str, line: &'static str, car: CarKind, density: u8) -> Card {
    Card { name, line, mode: Mode::Golf, car, density, rain: false }
}

const fn race(name: &'static str, line: &'static str, car: CarKind, density: u8) -> Card {
    Card { name, line, mode: Mode::Race, car, density, rain: false }
}

const fn wet(card: Card) -> Card {
    Card { rain: true, ..card }
}

/// The courses in the order of the deck. A list of its own, so that a new course in
/// `Road::ALL` changes nothing here.
const ROADS: [Road; 7] = [
    Road::LongDrive, Road::CoastBends, Road::RoughSide, Road::MidnightSpiral, Road::BeachBoulevard, Road::QuarryDrop,
    Road::MovieStudio,
];

/// A set for each week, and one card in it for each of `ROADS`. Two versions of it would show
/// different cards on one day, so only change it in a release that raises `RULES` or
/// `protocol::VERSION`, and see that the bot still gets to the end of every card.
static DECK: [[Card; 7]; 4] = [
    [
        golf("The usual", "No tricks today. There is always tomorrow.", CarKind::Coupe, MEDIUM),
        wet(race("Last orders", "An ice cream van in the rain. Somebody has to want one.", CarKind::IceCream, MEDIUM)),
        wet(golf("Mud bath", "The pickup was washed this morning.", CarKind::Pickup, LIGHT)),
        race("Night bus", "Twelve tons and a spiral. Please hold on.", CarKind::Bus, MEDIUM),
        golf("Street legal", "A golf cart in heavy traffic. It is still golf.", CarKind::GolfCart, HEAVY),
        golf("Loose stones", "A dirt bike, lent for the day. It likes this more than you do.", CarKind::DirtBike, LIGHT),
        race("Stand by", "Nobody told the extras that you are not real police.", CarKind::Police, HEAVY),
    ],
    [
        race("Flat out", "It is a scooter, so that is not a big word.", CarKind::Scooter, MEDIUM),
        golf("Meter running", "The taxi is lent. The tip is yours.", CarKind::Taxi, MEDIUM),
        race("Diversion", "Yes, the bus goes this way today.", CarKind::Bus, LIGHT),
        golf("Muscle memory", "It remembers straight roads. This is not one.", CarKind::Muscle, MEDIUM),
        wet(race("Lifeguard", "The beach is closed. Somebody has to drive there and say so.", CarKind::Police, HEAVY)),
        golf("Soft serve", "Seven jumps in an ice cream van. Whipped by the end.", CarKind::IceCream, LIGHT),
        wet(golf("Second unit", "Rain on every set. The insurance knows.", CarKind::Coupe, HEAVY)),
    ],
    [
        wet(race("Rush hour", "Everybody is late, it rains, and you have the pickup.", CarKind::Pickup, HEAVY)),
        golf("Slow food", "An ice cream van on the coast road. Mind the wafers.", CarKind::IceCream, MEDIUM),
        race("Block party", "The Dogleg, lent for the day. The neighbors will hear it.", CarKind::Dogleg, MEDIUM),
        wet(golf("Caddie's night", "A golf cart up a mountain, in the rain. Nobody asked it.", CarKind::GolfCart, LIGHT)),
        golf("Day off", "A cruiser by the sea. Nobody said you have to hurry.", CarKind::Cruiser, MEDIUM),
        golf("Hard hat", "The bus has no wings. This will come up.", CarKind::Bus, LIGHT),
        race("Chase scene", "You are the muscle car. They always lose it in the third act.", CarKind::Muscle, HEAVY),
    ],
    [
        race("Red eye", "The Shank, lent for the day. Look at the road, not the number.", CarKind::Rocket, LIGHT),
        golf("Sunday drive", "It is not Sunday. The Sandpiper does not mind.", CarKind::Woodie, MEDIUM),
        wet(golf("Pizza night", "A scooter, the city and rain. It gets there warm or not at all.", CarKind::Scooter, MEDIUM)),
        race("Wrong turn", "An ice cream van on a mountain at night. It has questions too.", CarKind::IceCream, MEDIUM),
        golf("Board meeting", "Straight over the boardwalk is allowed. Encouraged, even.", CarKind::Pickup, HEAVY),
        race("Company car", "The coupe goes back tonight. In one piece, please.", CarKind::Coupe, LIGHT),
        wet(golf("Take two", "A golf cart on six film sets, and it rains on all of them.", CarKind::GolfCart, MEDIUM)),
    ],
];

/// Places in `ROADS`, mixed anew every week.
fn mixed(week: u32) -> [usize; 7] {
    let hash = digest_of(&[b"zoomer daily\0", &week.to_le_bytes()]);
    let mut order = [0, 1, 2, 3, 4, 5, 6];
    for i in (1..order.len()).rev() {
        order.swap(i, usize::from(hash[i]) % (i + 1));
    }
    order
}

/// The same, but Monday never repeats the course of the Sunday before.
fn order(week: u32) -> [usize; 7] {
    let mut order = mixed(week);
    if order[0] == mixed(week.wrapping_sub(1))[6] {
        order.swap(0, 1);
    }
    order
}

/// Days since 1970, which change at midnight UTC.
pub fn day_of(seconds: u64) -> u32 {
    u32::try_from(seconds / DAY).unwrap_or(u32::MAX)
}

/// How long until the next one, as the end of a sentence.
pub fn next_in(seconds: u64) -> String {
    let left = DAY - seconds % DAY;
    match (left + 30 * 60) / (60 * 60) {
        _ if left < 60 * 60 => "in less than an hour".into(),
        1 => "in an hour".into(),
        hours => format!("in {hours} hours"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Daily {
    pub day: u32,
    /// See `identity::boards::week_of`.
    pub week: u32,
    pub road: Road,
    pub card: &'static Card,
}

impl Daily {
    pub fn on(day: u32) -> Self {
        let week = week_of(u64::from(day) * DAY);
        // Day 0 was a Thursday, and weeks begin on Mondays.
        let place = order(week)[(day % 7 + 3) as usize % 7];
        Self { day, week, road: ROADS[place], card: &DECK[(week % 4) as usize][place] }
    }

    /// The seed is up to the week: see `Game::begin_daily`.
    pub fn setup(&self) -> MatchSetup {
        let weather = if self.card.rain { Forecast::Rain } else { Forecast::Clear };
        let density = usize::from(self.card.density);
        MatchSetup { mode: self.card.mode, road: self.road, seed: 1, density, harm: Harm::Normal, weather, ..MatchSetup::default() }
    }

    /// The traffic for whoever can't ask a server: the same for all of them.
    pub fn made_up(&self) -> Week {
        let hash = digest_of(&[b"zoomer daily root\0", &self.week.to_le_bytes()]);
        Week { number: self.week, root: hash[..16].try_into().expect("16 bytes") }
    }
}

/// What the player has done of it, for the settings file.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Done {
    pub day: u32,
    /// `sim::rules_of` its vehicle at the time.
    pub rules: u16,
    /// The best result of that day, in steps as in `bests::ticks`.
    pub best: u32,
    /// The last day that paid the bonus.
    pub paid: u32,
}

/// The version of the rules for the vehicle of that day.
fn rules(day: u32) -> u16 {
    sim::rules_of(Daily::on(day).card.car)
}

impl Done {
    pub fn best(&self, day: u32) -> Option<u32> {
        (self.day == day && self.rules == rules(day) && self.best > 0).then_some(self.best)
    }

    /// Keeps the better one. True if this finish pays the bonus.
    pub fn finish(&mut self, day: u32, ticks: u32) -> bool {
        if self.best(day).is_none_or(|best| ticks < best) {
            (self.day, self.rules, self.best) = (day, rules(day), ticks);
        }
        // Not `<`: a clock that once ran ahead would keep the bonus from everybody until then.
        std::mem::replace(&mut self.paid, day) != day
    }

    pub fn to_text(&self) -> String {
        format!("{} {} {} {}", self.day, self.rules, self.best, self.paid)
    }

    /// All four numbers or nothing.
    pub fn from_text(text: &str) -> Self {
        let all: Option<Vec<u32>> = text.split_whitespace().map(|n| n.parse().ok()).collect();
        let Some(&[day, rules, best, paid]) = all.as_deref() else { return Self::default() };
        u16::try_from(rules).map_or_else(|_| Self::default(), |rules| Self { day, rules, best, paid })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{Phase, bot};

    /// If this changes, players with two versions of the game drive different cards on one day.
    #[test]
    fn the_same_card_on_every_computer() {
        let names: Vec<_> = (20_811..=20_824).map(|day| Daily::on(day).card.name).collect();
        let frozen = [
            "Second unit", "Flat out", "Muscle memory", "Soft serve", "Chase scene", "Day off", "Hard hat", "Caddie's night",
            "Block party", "Slow food", "Rush hour", "Take two", "Company car", "Pizza night",
        ];
        assert_eq!(names, frozen);
    }

    #[test]
    fn every_week_has_all_courses_and_every_card_has_a_board() {
        // A Monday.
        let first = 20_808;
        let days: Vec<_> = (first..first + 60 * 7).map(Daily::on).collect();
        assert!(days.windows(2).all(|d| d[0].road != d[1].road));
        for week in days.chunks(7) {
            assert!(week.iter().all(|d| d.week == week[0].week));
            for (i, d) in week.iter().enumerate() {
                assert!(week[..i].iter().all(|o| o.road != d.road && o.card.car != d.card.car), "{d:?}");
                let board = protocol::Board {
                    solo: true,
                    rules: sim::rules_of(d.card.car),
                    road: d.road.index(),
                    mode: d.card.mode.into(),
                    density: d.card.density,
                    damage: Harm::Normal.index(),
                    weather: u8::from(d.card.rain),
                };
                assert!(board.is_valid() && d.card.density < sim::NO_TRAFFIC, "{d:?}");
                assert!(CarKind::GARAGE.contains(&d.card.car), "{d:?}");
                // It would meet itself.
                assert!(!Road::LEGENDARY.contains(&d.road) || d.road.legend() != d.card.car, "{d:?}");
            }
        }
    }

    /// By hand before the deck is changed, in release. If one fails, change its car or traffic.
    #[test]
    #[ignore = "takes long"]
    fn every_card_can_be_finished() {
        let drive = |road: Road, card: &Card, seed: u64| {
            let weather = if card.rain { sim::Weather::Rain } else { sim::Weather::Clear };
            let setup = sim::Setup { road, mode: card.mode, density: card.density, car: card.car, harm: Harm::Normal, weather, tires: Default::default(), seed };
            let (mut w, mut input, mut events) = (setup.world(), sim::Input::default(), Vec::new());
            while w.phase != Phase::Done && w.clock < 8.0 * 60.0 {
                if w.tick % crate::THINKS == 0 {
                    input = bot::drive(&w);
                }
                w.step(input, &mut events);
                events.clear();
            }
            (w.phase == Phase::Done).then_some(w.clock)
        };
        let failed: Vec<_> = std::thread::scope(|scope| {
            let drive = &drive;
            let cards = DECK.iter().flat_map(|set| ROADS.into_iter().zip(set));
            let runs: Vec<_> = cards.map(|(road, card)| (card.name, scope.spawn(move || [1, 2, 3].map(|seed| drive(road, card, seed))))).collect();
            let done = runs.into_iter().map(|(name, run)| (name, run.join().expect("a drive failed")));
            done.inspect(|(name, times)| println!("{name:<16} {times:.0?}")).filter(|(_, times)| times.contains(&None)).collect()
        });
        assert!(failed.is_empty(), "{failed:?}");
    }
}
