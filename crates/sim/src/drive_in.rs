//! The Driving Range: a drive-in cinema among pines, for a Car Meet. The screen stands at the far end, with a lawn in
//! front of it for people only, then four rows of places with a post for the sound beside each, and behind the start grid
//! a snack bar one can walk into. The films are only pictures, so they are not in here.

use crate::{CarKind, meet::{HALF, Solid, solid}};

pub const FROM: f32 = -250.0;
/// The front of the screen, and the rail in front of the lawn.
pub const SCREEN: f32 = -102.4;
pub const RAIL: f32 = -124.5;
/// How wide and high the picture is, and how high its lower edge.
pub const PICTURE: (f32, f32, f32) = (38.4, 21.6, 6.4);

/// The house: half as wide, its front and its back, half as wide as the way in, and how high it is inside.
pub const HOUSE: (f32, f32, f32) = (15.6, -214.0, -232.0);
pub const DOOR: f32 = 5.0;
pub const DOOR_HIGH: f32 = 4.2;
pub const HIGH: f32 = 5.2;

/// The rows of places: where the middle of a car is, and where the posts are across.
pub const ROWS: [f32; 4] = [-135.0, -150.0, -165.0, -180.0];
pub const POSTS: [f32; 4] = [14.0, 22.4, 30.8, 39.2];
/// How far from its post the middle of a car is.
pub const BAY: f32 = 2.1;
/// How far from the middle a post with the number of the row stands.
pub const NUMBERS: f32 = 10.0;

/// Openings in the rail, and half as wide.
pub const GAPS: [f32; 5] = [-24.0, -12.0, 0.0, 12.0, 24.0];
pub const GAP: f32 = 0.9;

pub const SLIDE: Solid = solid(-29.0, -111.0, 1.2, 2.2, 3.8);
pub const SWINGS: Solid = solid(-23.0, -110.0, 2.0, 0.9, 2.8);
pub const SEESAW: Solid = solid(-29.0, -118.6, 1.8, 0.4, 0.9);
pub const FIRE: Solid = solid(26.0, -113.0, 1.2, 1.2, 0.7);
/// Benches around it, and the sign at the playground.
pub const BENCHES: [Solid; 4] = [solid(26.0, -109.7, 0.9, 0.25, 0.5), solid(26.0, -116.3, 0.9, 0.25, 0.5), solid(22.7, -113.0, 0.25, 0.9, 0.5), solid(29.3, -113.0, 0.25, 0.9, 0.5)];
pub const TRAP: Solid = solid(-19.4, -120.6, 0.2, 0.2, 1.6);
/// Chairs on the lawn: two groups of six.
pub const CHAIRS: [(f32, f32); 12] = [
    (-12.0, -118.6), (-9.0, -118.6), (-6.0, -118.6), (-12.0, -114.6), (-9.0, -114.6), (-6.0, -114.6),
    (6.0, -118.6), (9.0, -118.6), (12.0, -118.6), (6.0, -114.6), (9.0, -114.6), (12.0, -114.6),
];

pub const COUNTER: Solid = solid(0.0, -228.6, 8.5, 0.6, 1.1);
/// Tables with a bench on each side.
pub const BOOTHS: [Solid; 6] = [
    solid(-13.6, -217.6, 1.4, 1.3, 1.05), solid(-13.6, -222.4, 1.4, 1.3, 1.05), solid(-13.6, -227.2, 1.4, 1.3, 1.05),
    solid(13.6, -217.6, 1.4, 1.3, 1.05), solid(13.6, -222.4, 1.4, 1.3, 1.05), solid(13.6, -227.2, 1.4, 1.3, 1.05),
];
/// High tables for those who only came for a moment.
pub const TABLES: [Solid; 4] = [solid(-6.4, -220.8, 0.45, 0.45, 1.1), solid(6.4, -220.8, 0.45, 0.45, 1.1), solid(-6.4, -224.2, 0.45, 0.45, 1.1), solid(6.4, -224.2, 0.45, 0.45, 1.1)];
/// Napkins and butter, stools at the counter, and pots with plants.
pub const ISLAND: Solid = solid(0.0, -220.8, 1.25, 0.45, 1.05);
pub const STOOLS: [f32; 6] = [-7.0, -5.0, -3.0, 3.0, 5.0, 7.0];
pub const STOOLS_AT: f32 = -227.66;
pub const PLANTS: [(f32, f32); 4] = [(-5.7, -215.3), (5.7, -215.3), (-9.6, -228.4), (9.6, -228.4)];
pub const BIN: Solid = solid(-7.4, -215.4, 0.32, 0.32, 1.1);

pub const TICKETS: Solid = solid(0.0, -243.0, 1.4, 2.0, 3.2);
pub const PYLON: Solid = solid(24.0, -246.5, 2.2, 0.6, 13.5);
/// Poles with strings of lamps between them: along the rail, and in front of the snack bar.
pub const POLES: [Solid; 8] = [
    solid(-34.0, -126.0, 0.2, 0.2, 5.0), solid(-18.0, -126.0, 0.2, 0.2, 5.0), solid(-6.0, -126.0, 0.2, 0.2, 5.0),
    solid(6.0, -126.0, 0.2, 0.2, 5.0), solid(18.0, -126.0, 0.2, 0.2, 5.0), solid(34.0, -126.0, 0.2, 0.2, 5.0),
    solid(-19.0, -207.0, 0.2, 0.2, 6.2), solid(19.0, -207.0, 0.2, 0.2, 6.2),
];

pub(crate) const EDGES: [Solid; 9] = [
    solid(0.0, -90.0, HALF + 4.0, 11.0, 29.0),
    solid(-32.0, FROM, 24.0, 0.7, 3.2),
    solid(32.0, FROM, 24.0, 0.7, 3.2),
    solid(0.0, FROM, 8.0, 0.25, 1.1),
    // The walls of the snack bar.
    solid(-HOUSE.0, (HOUSE.1 + HOUSE.2) / 2.0, 0.3, 9.3, HIGH + 0.6),
    solid(HOUSE.0, (HOUSE.1 + HOUSE.2) / 2.0, 0.3, 9.3, HIGH + 0.6),
    solid(0.0, HOUSE.2, HOUSE.0, 0.3, HIGH + 0.6),
    solid(-(HOUSE.0 + DOOR) / 2.0, HOUSE.1, (HOUSE.0 - DOOR) / 2.0, 0.3, HIGH + 0.6),
    solid((HOUSE.0 + DOOR) / 2.0, HOUSE.1, (HOUSE.0 - DOOR) / 2.0, 0.3, HIGH + 0.6),
];
/// What only cars can't get past: the lawn, and the way into the snack bar.
pub(crate) const GATES: [Solid; 2] = [solid(0.0, (RAIL + SCREEN) / 2.0, HALF + 4.0, (SCREEN - RAIL) / 2.0, 14.0), solid(0.0, -222.4, DOOR + 0.4, 9.0, 14.0)];

/// Cars of others along both sides, and those in the rows, as at the mall: which way they look, 1 towards the screen.
pub const PARKED: [(CarKind, f32, f32); 5] = [
    (CarKind::Van, -1.0, -210.0), (CarKind::Pickup, -1.0, -218.0), (CarKind::Dogleg, 1.0, -200.0), (CarKind::IceCream, 1.0, -222.0), (CarKind::Taxi, 1.0, -212.0),
];
pub const OPEN: [(CarKind, f32, f32, f32); 17] = [
    (CarKind::Woodie, -32.9, ROWS[0], 1.0), (CarKind::Coupe, -20.3, ROWS[0], 1.0), (CarKind::Dogleg, 20.3, ROWS[0], 1.0), (CarKind::Bogetta, 37.1, ROWS[0], 1.0),
    (CarKind::Muscle, -41.3, ROWS[1], 1.0), (CarKind::Sedan, -24.5, ROWS[1], 1.0), (CarKind::Pickup, 16.1, ROWS[1], -1.0), (CarKind::Albatross, 32.9, ROWS[1], 1.0),
    (CarKind::Van, -37.1, ROWS[2], -1.0), (CarKind::GolfCart, -16.1, ROWS[2], 1.0), (CarKind::Taxi, 24.5, ROWS[2], 1.0), (CarKind::Coupe, 41.3, ROWS[2], 1.0),
    (CarKind::Pickup, -28.7, ROWS[3], -1.0), (CarKind::Muscle, -16.1, ROWS[3], 1.0), (CarKind::Sedan, 28.7, ROWS[3], 1.0), (CarKind::Woodie, 37.1, ROWS[3], 1.0),
    (CarKind::ShotCaller, -24.0, -222.0, 1.0),
];

/// Every post for the sound.
pub fn posts() -> impl Iterator<Item = (f32, f32)> {
    ROWS.into_iter().flat_map(|s| POSTS.into_iter().flat_map(move |x| [(-x, s + 0.5), (x, s + 0.5)]))
}

/// The pieces of the rail between the openings.
pub fn rail() -> impl Iterator<Item = Solid> {
    let ends = [-36.0, GAPS[0], GAPS[1], GAPS[2], GAPS[3], GAPS[4], 36.0];
    (0..6).map(move |i| {
        let from = if i == 0 { ends[0] } else { ends[i] + GAP };
        let to = if i == 5 { ends[6] } else { ends[i + 1] - GAP };
        solid((from + to) / 2.0, RAIL, (to - from) / 2.0, 0.12, 0.85)
    })
}

pub(crate) fn solids() -> impl Iterator<Item = Solid> {
    let parked = PARKED.map(|(kind, side, s)| solid(side * crate::meet::ROW, s, kind.spec().half_length, kind.spec().half_width, 1.4));
    let open = OPEN.map(|(kind, x, s, _)| solid(x, s, kind.spec().half_width, kind.spec().half_length, 1.4));
    let inside = STOOLS.map(|x| solid(x, STOOLS_AT, 0.24, 0.24, 0.75)).into_iter().chain(PLANTS.map(|(x, s)| solid(x, s, 0.36, 0.36, 1.3)));
    let numbers = ROWS.into_iter().flat_map(|s| [-NUMBERS, NUMBERS].map(|x| solid(x, s, 0.2, 0.2, 2.6)));
    let chairs = CHAIRS.map(|(x, s)| solid(x, s, 0.4, 0.7, 0.75));
    EDGES.into_iter().chain([SLIDE, SWINGS, SEESAW, FIRE, TRAP, ISLAND, COUNTER, BIN, TICKETS, PYLON]).chain(BOOTHS).chain(TABLES).chain(BENCHES).chain(POLES).chain(inside).chain(numbers).chain(rail()).chain(chairs).chain(posts().map(|(x, s)| solid(x, s, 0.2, 0.2, 1.35))).chain(parked).chain(open)
}

/// How high somebody's view can be here without going through a ceiling.
pub fn ceiling(x: f32, s: f32) -> f32 {
    if x.abs() < HOUSE.0 && (HOUSE.2..HOUSE.1 + 0.4).contains(&s) {
        if s > HOUSE.1 - 0.4 { DOOR_HIGH } else { HIGH - 0.3 }
    } else {
        f32::MAX
    }
}

/// Whether somebody is in the snack bar.
pub fn is_inside(x: f32, s: f32) -> bool {
    x.abs() < HOUSE.0 && (HOUSE.2..HOUSE.1).contains(&s)
}
