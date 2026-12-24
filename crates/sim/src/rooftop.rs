//! The Loft: the top deck of a parking garage on a Sunday morning, for a Car Meet. A wall runs all around it, the ramp
//! down is closed, and along the far edge golf balls are hit at the roofs of the neighbours. Where they fly is only for
//! show, so it is not in here.

use crate::{CarKind, meet::{HALF, Solid, solid}};

pub const FROM: f32 = -250.0;
pub const TO: f32 = -100.0;
/// How high the wall around the deck is, with the rail on top of it.
pub const WALL: f32 = 1.6;

/// The ring that is painted where people turn circles: its middle and how wide it is.
pub const RING: (f32, f32, f32) = (0.0, -152.0, 28.0);

/// The house with the elevators, and the hole with the ramp.
pub const HOUSE: Solid = solid(-38.0, -239.0, 18.0, 11.0, 6.2);
pub const RAMP: Solid = solid(39.5, -236.0, 16.5, 14.0, 2.6);

/// The roof over the coffee: its middle, half as wide and long, and how high its underside is.
pub const CANOPY: Solid = solid(-34.0, -222.6, 12.4, 5.4, 4.4);
pub const COUNTER: Solid = solid(-34.0, -225.2, 6.0, 0.6, 1.1);
pub const COLUMNS: [Solid; 2] = [solid(-45.0, -218.4, 0.35, 0.35, 4.4), solid(-23.0, -218.4, 0.35, 0.35, 4.4)];
pub const TABLES: [Solid; 3] = [solid(-39.4, -220.6, 0.45, 0.45, 1.1), solid(-34.0, -220.6, 0.45, 0.45, 1.1), solid(-28.6, -220.6, 0.45, 0.45, 1.1)];
pub const TICKETS: Solid = solid(-17.6, -242.0, 0.45, 0.75, 2.0);

/// Where the lawn for the golfers begins, half as wide, and what keeps the cars off it.
pub const TEES_FROM: f32 = -112.5;
pub const TEES_HALF: f32 = 24.0;
pub const POSTS: [f32; 9] = [-22.0, -16.5, -11.0, -5.5, 0.0, 5.5, 11.0, 16.5, 22.0];
/// The mats: where one stands to hit a ball, across, and how far along all of them are.
pub const MATS: [f32; 4] = [-13.5, -4.5, 4.5, 13.5];
pub const MATS_AT: f32 = -103.4;
/// The board with the scores.
pub const BOARD: Solid = solid(-26.5, -103.4, 1.6, 0.45, 4.4);

pub const TUBS: [Solid; 4] = [solid(-43.0, -104.5, 1.4, 1.4, 1.0), solid(43.0, -104.5, 1.4, 1.4, 1.0), solid(-13.0, -246.0, 1.4, 1.4, 1.0), solid(13.0, -246.0, 1.4, 1.4, 1.0)];
pub const SCOPES: [Solid; 2] = [solid(-54.6, -146.0, 0.28, 0.28, 1.5), solid(-54.6, -174.0, 0.28, 0.28, 1.5)];
/// Where somebody measures the wind, and two benches with an umbrella out in the open.
pub const PYLONS: [Solid; 2] = [solid(-51.5, -103.5, 0.35, 0.35, 7.8), solid(51.5, -103.5, 0.35, 0.35, 7.8)];
pub const ISLANDS: [Solid; 2] = [solid(-40.0, -194.0, 1.2, 0.7, 2.9), solid(40.0, -194.0, 1.2, 0.7, 2.9)];
pub const LAMPS: [f32; 5] = [-214.0, -188.0, -160.0, -132.0, -108.0];

pub(crate) const EDGES: [Solid; 6] = [
    solid(0.0, TO + 4.0, HALF + 4.0, 4.0, WALL),
    solid(0.0, FROM - 4.0, HALF + 4.0, 4.0, WALL),
    solid(-HALF - 2.0, -175.0, 2.0, 79.0, WALL),
    solid(HALF + 2.0, -175.0, 2.0, 79.0, WALL),
    HOUSE,
    RAMP,
];
/// What only cars can't get past: the lawn, and the tables with the coffee.
pub(crate) const GATES: [Solid; 2] = [solid(0.0, (TEES_FROM + TO) / 2.0, TEES_HALF, (TO - TEES_FROM) / 2.0, 14.0), solid(-34.0, -222.6, 12.0, 5.4, 14.0)];

/// Cars of others along both sides, and those out in the open, as at the mall.
pub const PARKED: [(CarKind, f32, f32); 18] = [
    (CarKind::Coupe, -1.0, -208.0), (CarKind::Woodie, -1.0, -200.0), (CarKind::Dogleg, -1.0, -196.0), (CarKind::Bogetta, -1.0, -180.0),
    (CarKind::Muscle, -1.0, -168.0), (CarKind::Albatross, -1.0, -152.0), (CarKind::Sedan, -1.0, -140.0), (CarKind::Pickup, -1.0, -124.0),
    (CarKind::ShotCaller, -1.0, -116.0), (CarKind::Van, 1.0, -212.0), (CarKind::Taxi, 1.0, -204.0), (CarKind::Muscle, 1.0, -196.0),
    (CarKind::Coupe, 1.0, -180.0), (CarKind::Bogetta, 1.0, -168.0), (CarKind::Woodie, 1.0, -156.0), (CarKind::Dogleg, 1.0, -140.0),
    (CarKind::Sedan, 1.0, -124.0), (CarKind::IceCream, 1.0, -116.0),
];
pub const OPEN: [(CarKind, f32, f32, f32); 5] = [
    (CarKind::Bogetta, 30.0, -105.5, 1.0), (CarKind::Albatross, 35.0, -105.5, 1.0), (CarKind::GolfCart, -35.0, -105.5, 1.0),
    (CarKind::Muscle, -4.5, -244.0, 1.0), (CarKind::Coupe, 4.5, -244.0, 1.0),
];

pub(crate) fn solids() -> impl Iterator<Item = Solid> {
    let parked = PARKED.map(|(kind, side, s)| solid(side * crate::meet::ROW, s, kind.spec().half_length, kind.spec().half_width, 1.4));
    let open = OPEN.map(|(kind, x, s, _)| solid(x, s, kind.spec().half_width, kind.spec().half_length, 1.4));
    let buckets = MATS.map(|x| solid(x + 1.7, MATS_AT, 0.25, 0.25, 0.85));
    let lamps = LAMPS.into_iter().flat_map(|s| [-54.8, 54.8].map(|x| solid(x, s, 0.2, 0.2, 8.5)));
    let posts = POSTS.map(|x| solid(x, TEES_FROM, 0.25, 0.25, 0.9));
    EDGES.into_iter().chain([COUNTER, TICKETS, BOARD]).chain(COLUMNS).chain(TABLES).chain(TUBS).chain(SCOPES).chain(PYLONS).chain(ISLANDS).chain(buckets).chain(posts).chain(lamps).chain(parked).chain(open)
}

/// How high somebody's view can be here without going through a ceiling.
pub fn ceiling(x: f32, s: f32) -> f32 {
    if (x - CANOPY.x).abs() < CANOPY.half_width && (s - CANOPY.s).abs() < CANOPY.half_length { CANOPY.high } else { f32::MAX }
}

/// Which mat somebody stands on.
pub fn mat(x: f32, s: f32) -> Option<usize> {
    MATS.iter().position(|m| (x - m).abs() < 1.2 && (s - MATS_AT).abs() < 1.4)
}
