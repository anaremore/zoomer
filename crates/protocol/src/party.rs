//! Party Night: five short events in a row, points after each, and a silly rule for the next one,
//! picked by whoever is last. The server decides everything about it, and says so in the room, which
//! is always sent whole. Downhill goes the same way, but there nobody picks: every round has a twist,
//! and everybody gets something else to roll down in, both drawn by the server.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use sim::{CarKind, Harm, Road, Twist};

use crate::{Event, Mode, Setup};

/// How many events an evening has.
pub const EVENTS: usize = 5;
/// How many rounds there are down the hill.
pub const HILL_ROUNDS: usize = 4;
/// So many rules are offered, or fewer if that is all there is.
pub const OFFERS: usize = 3;
/// Holes of mini golf in one event, and how long one of Cut Up goes on, in steps.
pub const PARTY_HOLES: usize = 3;
pub const PARTY_CUT_UP: u32 = 2 * 60 * sim::TICK_RATE;
/// Average distance between vehicles in a lane at rush hour.
const RUSH: f32 = 34.0;
/// The same where traffic comes up the hill, in the two lanes that go there.
const UPHILL: f32 = 75.0;

/// Makes one event of the evening sillier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Rule {
    Bus,
    Scooters,
    Carts,
    Ice,
    RushHour,
    MoonBall,
    FullTank,
    BumperCars,
    NoBrakes,
    /// For the leader only, like the next.
    Mirror,
    IceCream,
    /// Only down the hill, like all that follow.
    Fore,
    Oncoming,
    Soda,
    Mixed,
    Fog,
}

impl Rule {
    /// In the order of their numbers.
    pub const EVERY: [Self; 16] = [
        Self::Bus, Self::Scooters, Self::Carts, Self::Ice, Self::RushHour, Self::MoonBall, Self::FullTank, Self::BumperCars,
        Self::NoBrakes, Self::Mirror, Self::IceCream, Self::Fore, Self::Oncoming, Self::Soda, Self::Mixed, Self::Fog,
    ];
    /// What can happen down the hill. Soda no longer does, as it is about getting down without an engine. It keeps
    /// its number, for servers and games that still have it.
    pub const HILL: [Self; 9] = [
        Self::Fore, Self::Oncoming, Self::Mixed, Self::Fog, Self::Ice, Self::NoBrakes, Self::Bus, Self::Scooters, Self::Carts,
    ];
    /// What Party Night has.
    pub const ALL: [Self; 11] = [
        Self::Bus, Self::Scooters, Self::Carts, Self::Ice, Self::RushHour, Self::MoonBall, Self::FullTank, Self::BumperCars,
        Self::NoBrakes, Self::Mirror, Self::IceCream,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Bus => "Bus drivers",
            Self::Scooters => "Scooter club",
            Self::Carts => "Cart party",
            Self::Ice => "Black ice",
            Self::RushHour => "Rush hour",
            Self::MoonBall => "Moon ball",
            Self::FullTank => "Endless boost",
            Self::BumperCars => "Bumper cars",
            Self::NoBrakes => "No brakes",
            Self::Mirror => "Mixed-up leader",
            Self::IceCream => "Ice cream duty",
            Self::Fore => "Fore!",
            Self::Oncoming => "Wrong way up",
            Self::Soda => "Soda rockets",
            Self::Mixed => "Mixed-up steering",
            Self::Fog => "Pea soup",
        }
    }

    /// Its name for files.
    pub fn key(self) -> String {
        self.name().to_lowercase().replace(' ', "-").replace('!', "")
    }

    /// What it does, in one short line.
    pub fn text(self) -> &'static str {
        match self {
            Self::Bus => "Everybody drives a bus.",
            Self::Scooters => "Everybody rides a scooter.",
            Self::Carts => "Everybody drives a golf cart.",
            Self::Ice => "The road is icy. Good luck in the bends.",
            Self::RushHour => "Far more traffic than usual.",
            Self::MoonBall => "The ball flies as if it were on the moon.",
            Self::FullTank => "Your boost never runs out.",
            Self::BumperCars => "Cars push each other, and nothing breaks.",
            Self::NoBrakes => "The brakes are broken. The handbrake still works.",
            Self::Mirror => "The leader's steering is the wrong way round.",
            Self::IceCream => "The leader drives the ice cream van.",
            Self::Fore => "Giant golf balls roll down the hill, faster than you do.",
            Self::Oncoming => "Somebody told the traffic to come up this way.",
            Self::Soda => "One shaken bottle of soda on the back. Boost to open it, until it is empty.",
            Self::Mixed => "Everybody's steering is the wrong way round.",
            Self::Fog => "Thick fog. The road is in there somewhere.",
        }
    }

    /// Whether it hits only the player with the most points.
    pub fn is_for_leader(self) -> bool {
        matches!(self, Self::Mirror | Self::IceCream)
    }

    /// Whether it changes anything about this event, and leaves it one that can be played.
    pub fn suits(self, setup: &Setup) -> bool {
        let (putt, cut_up, quarry) = (setup.is_putt(), setup.is_cut_up(), setup.road == Road::QuarryDrop.index());
        let own_car = !setup.in_carts();
        match self {
            Self::Bus | Self::Scooters | Self::Carts | Self::IceCream => own_car,
            // The way down the mountain would take forever, and on sand nobody would see it.
            Self::Ice => setup.road != Road::MidnightSpiral.index() && !quarry,
            Self::Mirror => true,
            // Among the jumps nobody would get through it.
            Self::RushHour => !putt && !cut_up && !quarry && setup.density < 3,
            Self::MoonBall => setup.mode == Mode::Golf && !putt,
            Self::FullTank => !putt,
            Self::BumperCars => !putt && !cut_up && !setup.contact,
            // On the putting course one would roll off the edge again and again.
            Self::NoBrakes => !putt,
            Self::Fore | Self::Oncoming | Self::Soda | Self::Mixed | Self::Fog => setup.is_downhill(),
        }
    }

    /// What everybody has to drive, or only the leader.
    pub fn car(self) -> Option<CarKind> {
        match self {
            Self::Bus => Some(CarKind::Bus),
            Self::Scooters => Some(CarKind::Scooter),
            Self::Carts => Some(CarKind::GolfCart),
            Self::IceCream => Some(CarKind::IceCream),
            _ => None,
        }
    }

    /// The event with this rule.
    pub fn bend(self, setup: Setup, leader: u8) -> Setup {
        let setup = Setup { silly: Some(Silly { rule: self, leader }), ..setup };
        match self {
            Self::Carts => Setup { carts: true, ..setup },
            Self::BumperCars => Setup { contact: true, damage: Harm::Off.index(), ..setup },
            _ => setup,
        }
    }
}

/// A rule at work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Silly {
    pub rule: Rule,
    /// Who had the most points when it was picked.
    pub leader: u8,
}

impl Silly {
    /// What it means for this player's own world.
    pub fn twist(self, you: u8) -> Option<Twist> {
        match self.rule {
            Rule::MoonBall => Some(Twist::Moon),
            Rule::FullTank => Some(Twist::FullTank),
            Rule::NoBrakes => Some(Twist::NoBrakes),
            Rule::Fore => Some(Twist::Fore),
            Rule::Soda => Some(Twist::FullTank),
            Rule::Mixed => Some(Twist::Mirror),
            Rule::Fog => Some(Twist::Fog),
            Rule::Mirror => (you == self.leader).then_some(Twist::Mirror),
            _ => None,
        }
    }

    pub fn car(self, you: u8) -> Option<CarKind> {
        self.rule.car().filter(|_| !self.rule.is_for_leader() || you == self.leader)
    }

    pub fn spacing(self) -> Option<f32> {
        match self.rule {
            Rule::RushHour => Some(RUSH),
            Rule::Oncoming => Some(UPHILL),
            _ => None,
        }
    }
}

/// How far the evening is. The points are with the players.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Night {
    /// The event that is being played or comes next, from 0. After the last one there are `events`.
    pub event: u8,
    /// How many there are, which may be fewer than there is room for in `plan`.
    pub events: u8,
    pub plan: [Event; EVENTS],
    pub stage: Stage,
}

/// All times are server time, in microseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Playing,
    Standings { until: u64 },
    /// Only `picker` may choose, and only one of these.
    Picking { until: u64, picker: u8, offers: [Option<Rule>; OFFERS] },
    /// What it is going to be, and who chose it. `NOBODY` if time ran out.
    Reveal { until: u64, silly: Silly, by: u8 },
    /// It has a winner.
    Over,
}

impl Night {
    pub(crate) fn is_sane(&self) -> bool {
        usize::from(self.events) <= EVENTS && self.event <= self.events && self.plan.iter().all(|e| sim::Road::is_known(e.road))
    }

    /// The event that comes next, or is being played.
    pub fn next(&self) -> Option<Event> {
        self.plan[..usize::from(self.events)].get(usize::from(self.event)).copied()
    }

    pub fn is_last(&self) -> bool {
        self.event + 1 == self.events
    }

    /// Whether these are the rounds of Downhill.
    pub fn is_downhill(&self) -> bool {
        self.plan[0].road == Road::Downhill.index()
    }
}

/// Points for a place, from 0. The last event counts double, so that nobody has lost before it.
pub fn points(event: usize, place: usize) -> u8 {
    let points = [5, 3, 2, 1].get(place).copied().unwrap_or(0);
    if event + 1 == EVENTS { points * 2 } else { points }
}

/// The same down the hill: getting down at all is worth something, whoever is first.
pub fn hill_points(round: usize, place: usize, down: bool) -> u8 {
    let points = if down { 2 + [3, 2, 1].get(place).copied().unwrap_or(0) } else { 0 };
    if round + 1 == HILL_ROUNDS { points * 2 } else { points }
}

/// Whoever comes first in this order is ahead: more points, or else more of them in the latest event,
/// or in the one before that, and so on.
pub fn standing(a: &[u8; EVENTS], b: &[u8; EVENTS]) -> Ordering {
    total(b).cmp(&total(a)).then_with(|| b.iter().rev().cmp(a.iter().rev()))
}

pub fn total(points: &[u8; EVENTS]) -> u8 {
    points.iter().fold(0, |sum, p| sum.saturating_add(*p))
}

/// Everybody of the evening with their place, from 0. Whoever is level shares one.
pub fn standings<P>(players: &[P], points: impl Fn(&P) -> &[u8; EVENTS]) -> Vec<(usize, &P)> {
    let mut all: Vec<&P> = players.iter().collect();
    all.sort_by(|a, b| standing(points(a), points(b)));
    let place = |p: &P| all.iter().filter(|o| standing(points(o), points(p)) == Ordering::Less).count();
    all.iter().map(|p| (place(p), *p)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_players_are_told_apart_by_the_latest_event() {
        assert_eq!(standing(&[5, 1, 0, 0, 0], &[1, 5, 0, 0, 0]), Ordering::Greater);
        assert_eq!(standing(&[5, 3, 0, 0, 0], &[1, 5, 0, 0, 0]), Ordering::Less);
        assert_eq!(standing(&[3, 3, 0, 0, 0], &[3, 3, 0, 0, 0]), Ordering::Equal);
        // Whoever won the first four and is last in the end can still be caught from behind.
        assert!(total(&[5, 3, 3, 3, 2]) < total(&[1, 5, 1, 1, 10]));
    }
}
