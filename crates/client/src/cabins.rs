//! What it is like in the vehicles from the road. A saloon, a stretched limousine and a lowrider all drive like
//! `CarKind::Sedan`, but nobody would take one for another from the driver's seat. A `Cabin` says what somebody really
//! sits in, and everything that builds an inside asks for that: the driver, who rides along, who looks in, an open door
//! and the mirrors.
//!
//! None of it is there for ordinary traffic, whose windows are dark.

use bevy::prelude::*;
use sim::{CarKind, Kind, World, studio::PROP};

use crate::{
    art::{Rgb, Shape},
    bodywork::{self, Top},
    garage,
    rides::{self, LARGER, LINING},
    rough::crew,
    scene::{CHROME, PAINT},
    trim::mix,
};

/// Which inside a vehicle has, next to what it drives like.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Make {
    /// The one that belongs to the kind of car, as in everything from the garage.
    Usual,
    Saloon,
    Hatchback,
    /// The one that is packed for the holidays.
    Wagon,
    // Those of the film studio.
    Limousine,
    Stunt,
    Crew,
    Cart,
    Cases,
    Camper,
    Hauler,
    /// One of the club's, in this style.
    Lowrider(u32),
}

/// What somebody sits in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cabin {
    /// Whose dashboard and seats these are. For the carts of the film studio that is not what they drive like.
    pub kind: CarKind,
    pub make: Make,
    pub paint: Rgb,
}

impl From<CarKind> for Cabin {
    fn from(kind: CarKind) -> Self {
        Self { kind, make: Make::Usual, paint: garage::paint(kind) }
    }
}

/// What most of it is made of, the seats, and the thin band along the dashboard.
#[derive(Clone, Copy)]
pub struct Colors {
    pub shell: Rgb,
    pub seats: Rgb,
    pub band: Rgb,
}

pub const CREAM: Rgb = 0xFBEBCF;
pub const BRASS: Rgb = 0xD9A53A;
const TIMBER: Rgb = 0x9A6238;

impl Cabin {
    /// `club` is the style of a lowrider, see `crew::style`.
    pub fn of(kind: Kind, color: u32, club: Option<u32>) -> Self {
        if let Some(style) = club {
            return Self { kind: CarKind::Sedan, make: Make::Lowrider(style), paint: crew::candy(style) };
        }
        let which = rides::style(kind, color);
        let (car, make) = match (kind, which.checked_sub(PROP)) {
            (Kind::Car, Some(0 | 1)) => (CarKind::Sedan, Make::Limousine),
            (Kind::Car, Some(2)) => (CarKind::Sedan, Make::Stunt),
            (Kind::Car, Some(3)) => (CarKind::Sedan, Make::Crew),
            (Kind::Car, Some(_)) => (CarKind::GolfCart, Make::Cart),
            (Kind::Car, None) => (CarKind::Sedan, [Make::Saloon, Make::Hatchback, Make::Wagon][which as usize % 3]),
            (Kind::Van, Some(_)) => (CarKind::Van, Make::Cases),
            (Kind::Van, None) => (CarKind::Van, Make::Camper),
            (Kind::Truck, _) => (CarKind::Truck, Make::Hauler),
            _ => return kind.car().into(),
        };
        Self { kind: car, make, paint: rides::road_paint(kind, which) }
    }

    /// What sits on this seat of the world. `driven` is the kind that its driver has, which can be a step ahead or behind.
    pub fn at(world: &World, vehicle: u32, driven: CarKind) -> Self {
        let there = world.traffic.vehicles.get(vehicle as usize).filter(|v| v.kind.car() == driven);
        there.map_or(driven.into(), |v| Self::of(v.kind, v.color, crew::style(world, vehicle)))
    }

    /// What the player drives.
    pub fn mine(world: &World) -> Self {
        Self::at(world, world.ride, world.car.kind)
    }

    /// From the space that seats, eyes and dashboard are measured in to that of the vehicle.
    pub fn frame(self) -> Transform {
        match self.make {
            Make::Cart => Transform::from_scale(Vec3::splat(LARGER)),
            Make::Lowrider(_) => Transform::from_xyz(0.0, -crew::LOWER, 0.0),
            _ => Transform::IDENTITY,
        }
    }

    /// The end of its right exhaust. The cart of the studio is as large as a car for the rules, but not to look at.
    pub fn exhaust(self) -> Vec3 {
        garage::fit(self.kind).exhaust * self.frame().scale
    }

    /// The windows and the roof, in its own space, if they are others than usual.
    pub fn top(self) -> Option<Top> {
        Some(match self.make {
            Make::Saloon | Make::Stunt => bodywork::saloon_top(0),
            Make::Hatchback | Make::Limousine | Make::Crew => bodywork::saloon_top(1),
            Make::Wagon => bodywork::saloon_top(2),
            Make::Lowrider(style) => {
                let top = crew::top(style);
                Top { y: (top.y.0 + crew::LOWER, top.y.1 + crew::LOWER), ..top }
            }
            _ => return None,
        })
    }

    /// The metal around the hole for the cabin, in its own space.
    pub fn metal(self) -> Shape {
        match self.make {
            Make::Lowrider(_) => {
                let mut m = Shape::new();
                m.add(&crew::BOAT.build(self.paint), Transform::from_xyz(0.0, crew::LOWER, 0.0));
                m
            }
            _ if self.kind == CarKind::Sedan => bodywork::SALOON.build(self.paint),
            _ => garage::body(self.kind, self.paint),
        }
    }

    /// None for those that have always had their own.
    pub fn colors(self) -> Option<Colors> {
        let it = |shell, seats, band| Some(Colors { shell, seats, band });
        match self.make {
            Make::Usual => None,
            Make::Limousine => it(0x2B2836, CREAM, BRASS),
            Make::Stunt => it(0x2C2A34, 0x55525F, self.paint),
            Make::Crew => it(0x27303A, 0x5F6C78, CHROME),
            Make::Cart => it(0x4A3C34, CREAM, CREAM),
            Make::Cases => it(0x30343F, 0x7A8190, self.paint),
            Make::Lowrider(_) => it(mix(0x1E1A2C, self.paint, 0.30), mix(CREAM, self.paint, 0.24), BRASS),
            Make::Saloon | Make::Hatchback | Make::Wagon | Make::Camper | Make::Hauler => {
                let (shell, seats, band) = suits(self.paint);
                it(shell, seats, if self.make == Make::Wagon { TIMBER } else { band })
            }
        }
    }

    /// The inside of its posts and its roof, which belongs to the body.
    pub fn lining(self) -> Rgb {
        self.colors().map_or(LINING, |c| crate::panels::shade(c.shell, 1.1))
    }
}

/// Deep shells of the same family as the paint, and calm seats. The paint itself is only in the band.
fn suits(paint: Rgb) -> (Rgb, Rgb, Rgb) {
    match paint {
        0xE0733C | 0xE8792F => (0x3B2D2C, 0xB88258, CREAM),
        0xF3E3C8 => (0x423332, 0xC29368, CHROME),
        0x5C8FB8 => (0x2D3852, 0x8A9BB3, CHROME),
        0x4F7F62 => (0x283C39, 0xC9B491, CREAM),
        0xEDB23F | 0xF0B93E => (0x3C303A, 0xB9A48A, paint),
        0x8C5F86 | 0x6B4AA8 => (0x362C4A, 0x9C8EA8, CHROME),
        0xA9C7C0 => (0x2A414A, 0xDECDB2, paint),
        0x2A8C92 => (0x24393F, 0xC4B59A, CREAM),
        // The black truck of the film studio.
        _ => (0x2A2B3A, 0x8B8A9A, PAINT),
    }
}
