//! The Lucky Lie: a casino in the desert, for a Car Meet. The cars stay in front of it, and whoever gets out can walk in
//! through the open front. Like the mall it lies around the start grid. The cards are not in here: the server deals them.

use std::sync::LazyLock;

use crate::{CarKind, meet::{HALF, ROW, Solid, solid}};

pub const FROM: f32 = -250.0;
/// The front of the building, and the wall at the back of the room.
pub const FRONT: f32 = -108.0;
pub const BACK: f32 = -72.0;
/// Half as wide as the room, and as the way in.
pub const ROOM: f32 = 24.0;
pub const DOOR: f32 = 6.0;
/// How high the way in is, the room, and its middle, which reaches this far to each side and from here to there.
pub const DOOR_HIGH: f32 = 4.5;
pub const HIGH: f32 = 6.5;
pub const ATRIUM: (f32, f32, f32, f32) = (9.0, -99.0, -80.0, 8.0);
/// The posts between which people get in, but no car.
pub const POSTS: f32 = -109.0;

/// The roof one drives under: half as wide, from here to there, and how high it is from below.
pub const CANOPY: (f32, f32, f32, f32) = (15.0, -126.0, -114.0, 5.5);
pub const PILLARS: [Solid; 4] = [
    solid(-13.0, -124.0, 0.6, 0.6, 5.5), solid(13.0, -124.0, 0.6, 0.6, 5.5), solid(-13.0, -115.5, 0.6, 0.6, 5.5), solid(13.0, -115.5, 0.6, 0.6, 5.5),
];
/// In the middle of the drive, with a golden ball on top.
pub const FOUNTAIN: Solid = solid(0.0, -149.0, 3.0, 3.0, 1.0);
/// One post of the sign towards the highway, and the desk where nobody parks cars.
pub const PYLON: Solid = solid(24.0, -232.0, 2.4, 0.6, 12.0);
pub const VALET: Solid = solid(9.5, -111.6, 0.6, 0.45, 1.3);
/// Palms in tubs.
pub const PALMS: [Solid; 4] = [
    solid(-20.0, -122.0, 1.1, 1.1, 1.0), solid(20.0, -122.0, 1.1, 1.1, 1.0), solid(-32.0, -112.0, 1.1, 1.1, 1.0), solid(32.0, -112.0, 1.1, 1.1, 1.0),
];
/// Two long beds with a piece of the desert in them, and the poles of the lamps.
pub const BEDS: [Solid; 2] = [solid(-14.5, -205.0, 1.7, 19.0, 0.3), solid(14.5, -205.0, 1.7, 19.0, 0.3)];
pub const POLES: [Solid; 6] = [
    solid(-31.0, -222.0, 0.22, 0.22, 7.0), solid(33.0, -214.0, 0.22, 0.22, 7.0), solid(-31.0, -186.0, 0.22, 0.22, 7.0),
    solid(31.0, -182.0, 0.22, 0.22, 7.0), solid(-37.5, -134.0, 0.22, 0.22, 7.0), solid(37.5, -134.0, 0.22, 0.22, 7.0),
];
/// The feet of the arch behind the stage, and what holds the roofs over the best places along both sides.
pub const ARCH: [Solid; 2] = [solid(-33.4, -142.4, 0.4, 0.4, 5.4), solid(-20.6, -142.4, 0.4, 0.4, 5.4)];
pub const PORTS: [Solid; 6] = [
    solid(-55.4, -145.0, 0.2, 0.2, 3.9), solid(-55.4, -137.0, 0.2, 0.2, 3.9), solid(-55.4, -129.0, 0.2, 0.2, 3.9),
    solid(55.4, -145.0, 0.2, 0.2, 3.9), solid(55.4, -137.0, 0.2, 0.2, 3.9), solid(55.4, -129.0, 0.2, 0.2, 3.9),
];
/// Where one car at a time is shown to everybody: painted, with lights around it. Its middle and how wide it is.
pub const STAGE: (f32, f32, f32) = (-27.0, -150.0, 6.5);

/// The lights around the back of it.
pub const LIGHTS: [Solid; 5] = [
    solid(-20.58, -146.25, 0.13, 0.13, 0.58), solid(-23.34, -143.87, 0.13, 0.13, 0.58), solid(-27.0, -143.0, 0.13, 0.13, 0.58),
    solid(-30.66, -143.87, 0.13, 0.13, 0.58), solid(-33.42, -146.25, 0.13, 0.13, 0.58),
];
/// The rim of the fountain, with what stands around it.
pub const RIM: Solid = solid(FOUNTAIN.x, FOUNTAIN.s, 3.5, 3.5, 1.0);
/// Ropes on both sides of where one gets out, and the sign beside the car of the boss.
pub const ROPES: [Solid; 2] = [solid(6.3, -116.4, 0.2, 3.7, 1.07), solid(11.9, -116.4, 0.2, 3.7, 1.07)];
pub const BOSS: Solid = solid(23.6, -153.6, 0.85, 0.32, 1.6);

/// Cards against the house: the table, and from where to where around it people sit.
pub const TABLE: Solid = solid(0.0, -89.0, 1.75, 1.0, 0.95);
/// Where the stools of the table stand, from the left as seen by whoever sits there.
pub const STOOLS: [(f32, f32); 4] = [(-2.0, -89.35), (-0.9, -90.3), (0.9, -90.3), (2.0, -89.35)];
/// Whoever deals.
pub const DEALER: (f32, f32) = (0.0, -87.45);
/// The other table, for which there is nobody to deal yet.
pub const POKER: Solid = solid(-14.5, -90.0, 1.9, 1.15, 0.9);
/// Where one sits at it, in the order of play.
pub const POKER_STOOLS: [(f32, f32); 4] = [(-15.6, -91.75), (-15.6, -88.25), (-13.4, -88.25), (-13.4, -91.75)];
/// Machines: against the wall on the right, and back to back in front of it.
pub const SLOTS: [Solid; 2] = [solid(23.4, -91.0, 0.6, 12.0, 2.3), solid(16.6, -91.0, 0.9, 8.0, 2.3)];
/// One after the other along the wall, then on both sides of the island. The last one stands at its end towards the
/// door, where it belongs to nobody but Dollah.
pub const DOLLAH: usize = 17 + 12 + 12;
pub const MACHINES: usize = DOLLAH + 1;
/// Where the regulars sit.
pub const TAKEN: [usize; 7] = [1, 2, 5, 8, 9, 13, 15];

/// Where a machine stands, and which way it looks: to a side, or towards the door.
pub fn machine(i: usize) -> (f32, f32, (f32, f32)) {
    let ([wall, island], along) = (SLOTS, |of: Solid, i: usize, count: f32| of.s - of.half_length + (i as f32 + 0.5) / count * of.half_length * 2.0);
    match i {
        0..17 => (wall.x - wall.half_width + 0.1, along(wall, i, 17.0), (-1.0, 0.0)),
        17..29 => (island.x - 0.12, along(island, i - 17, 12.0), (-1.0, 0.0)),
        DOLLAH => (ENDS[0].x, ENDS[0].s - ENDS[0].half_length, (0.0, -1.0)),
        _ => (island.x + 0.12, along(island, i - 29, 12.0), (1.0, 0.0)),
    }
}

/// Its stool, this far in front of it.
pub const SEAT: f32 = 0.62;

/// Where its stool is.
pub fn seat(i: usize) -> (f32, f32) {
    let (x, s, (dx, ds)) = machine(i);
    (x + dx * SEAT, s + ds * SEAT)
}

/// The one of these places that is nearest, and not further away than that.
fn nearest(all: impl Iterator<Item = (usize, (f32, f32))>, from: (f32, f32), reach: f32) -> Option<usize> {
    let mut best = (None, reach * reach);
    for (i, (x, s)) in all {
        let (dx, ds) = (x - from.0, s - from.1);
        let far = dx * dx + ds * ds;
        if far < best.1 {
            best = (Some(i), far);
        }
    }
    best.0
}

/// The machine somebody on foot is in front of, if nobody of the house sits there.
pub fn machine_at(x: f32, s: f32) -> Option<usize> {
    let stools = (0..MACHINES).filter(|i| !TAKEN.contains(i)).map(|i| (i, seat(i)));
    nearest(stools, (x, s), 1.0)
}

/// Around each of the tables, half as wide and half as long: railings at the corners, with room to walk in on every side.
pub const PITS: [Solid; 2] = [solid(TABLE.x, TABLE.s, 5.6, 5.5, 0.95), solid(POKER.x, POKER.s, 5.0, 5.4, 0.95)];
/// How long a railing is, and half as thick.
pub const RAIL: (f32, f32) = (1.7, 0.13);

/// Two railings for each corner.
pub fn rails() -> impl Iterator<Item = Solid> {
    let (long, thick) = RAIL;
    PITS.into_iter().flat_map(move |p| {
        [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter().flat_map(move |(a, b)| {
            let (x, s) = (p.x + a * p.half_width, p.s + b * p.half_length);
            [solid(x - a * long / 2.0, s, long / 2.0, thick, p.high), solid(x, s - b * long / 2.0, thick, long / 2.0, p.high)]
        })
    })
}

/// Benches on both sides of the way in, a low table between the sofas, and what stands between them and the poker.
pub const BENCHES: [Solid; 2] = [solid(-7.7, -102.2, 0.7, 1.5, 0.95), solid(7.7, -102.2, 0.7, 1.5, 0.95)];
pub const COFFEE: Solid = solid(-16.3, -105.0, 0.8, 0.42, 0.45);
pub const SCREEN: Solid = solid(-20.7, -97.8, 2.1, 0.2, 2.5);
/// What stands at both ends of the island of machines, Top Dollah towards the door and a tower, and the piers beside the way out.
pub const ENDS: [Solid; 2] = [solid(16.6, -99.6, 0.95, 0.5, 2.7), solid(16.6, -82.4, 0.95, 0.5, 2.7)];
pub const PIERS: [Solid; 2] = [solid(-6.9, -106.8, 0.6, 0.35, 4.6), solid(6.9, -106.8, 0.6, 0.35, 4.6)];

/// The cabinet with everything that anybody has ever won.
pub const CUPS: Solid = solid(-23.62, -88.6, 0.26, 1.5, 2.2);

pub const BAR: Solid = solid(-14.0, -75.6, 8.0, 0.65, 1.15);
pub const CAGE: Solid = solid(7.0, -73.2, 4.5, 1.2, 4.0);
/// Columns around the middle of the room, and palms beside the way in.
pub const COLUMNS: [Solid; 4] = [solid(-8.6, -98.6, 0.45, 0.45, 8.0), solid(8.6, -98.6, 0.45, 0.45, 8.0), solid(-8.6, -80.4, 0.45, 0.45, 8.0), solid(8.6, -80.4, 0.45, 0.45, 8.0)];
pub const TUBS: [Solid; 2] = [solid(-9.5, -105.6, 0.8, 0.8, 0.9), solid(9.5, -105.6, 0.8, 0.8, 0.9)];

/// The building on both sides of the room, its front on both sides of the way in, its back, and what is around the lot.
pub(crate) const EDGES: [Solid; 8] = [
    solid(-(ROOM + HALF + 4.0) / 2.0, (FRONT + BACK) / 2.0, (HALF + 4.0 - ROOM) / 2.0, (BACK - FRONT) / 2.0, 14.0),
    solid((ROOM + HALF + 4.0) / 2.0, (FRONT + BACK) / 2.0, (HALF + 4.0 - ROOM) / 2.0, (BACK - FRONT) / 2.0, 14.0),
    solid(-(ROOM + DOOR) / 2.0, FRONT + 0.4, (ROOM - DOOR) / 2.0, 0.4, 14.0),
    solid((ROOM + DOOR) / 2.0, FRONT + 0.4, (ROOM - DOOR) / 2.0, 0.4, 14.0),
    solid(0.0, BACK + 10.0, ROOM + 4.0, 10.0, 14.0),
    solid(-31.5, FROM, 25.0, 0.7, 1.4),
    solid(31.5, FROM, 25.0, 0.7, 1.4),
    solid(0.0, FROM, 6.5, 0.25, 1.1),
];
/// What only cars can't get past.
pub(crate) const GATE: Solid = solid(0.0, POSTS + 4.85, DOOR + 0.65, 5.15, 14.0);

/// Cars of others, as at the mall. People who go to a casino like to be seen arriving.
pub const PARKED: [(CarKind, f32, f32); 24] = [
    (CarKind::Bogetta, -1.0, -240.0), (CarKind::Sedan, -1.0, -232.0), (CarKind::Albatross, -1.0, -228.0), (CarKind::Muscle, -1.0, -216.0),
    (CarKind::Coupe, -1.0, -208.0), (CarKind::GolfCart, -1.0, -204.0), (CarKind::ShotCaller, -1.0, -192.0), (CarKind::Taxi, -1.0, -184.0),
    (CarKind::Woodie, -1.0, -176.0), (CarKind::Dogleg, -1.0, -164.0), (CarKind::Muscle, -1.0, -156.0), (CarKind::Sedan, -1.0, -140.0),
    (CarKind::Pickup, 1.0, -240.0), (CarKind::Coupe, 1.0, -232.0), (CarKind::Bogetta, 1.0, -220.0), (CarKind::Van, 1.0, -212.0),
    (CarKind::Taxi, 1.0, -200.0), (CarKind::Albatross, 1.0, -188.0), (CarKind::Dogleg, 1.0, -180.0),
    (CarKind::Bogetta, -1.0, -144.0), (CarKind::Coupe, -1.0, -132.0), (CarKind::Muscle, 1.0, -144.0), (CarKind::Woodie, 1.0, -136.0), (CarKind::Coupe, 1.0, -132.0),
];
/// The one of the boss, which is on show in the open.
pub const OPEN: [(CarKind, f32, f32, f32); 1] = [(CarKind::Albatross, 27.0, -150.0, -1.0)];
/// Those that anybody can try, as at the mall, and the one with which nobody has ever been driven to their room.
pub const LENT: [crate::meet::Lent; 5] = [
    (CarKind::Muscle, 24.5, -130.0, -1.0, 1), (CarKind::Dogleg, 28.5, -130.0, -1.0, 3),
    (CarKind::Bogetta, -24.5, -130.0, -1.0, 0), (CarKind::Woodie, -28.5, -130.0, -1.0, 2), (CarKind::GolfCart, 15.6, -111.4, -1.0, 6),
];

/// The car that nobody has won so far, and two round sofas.
pub const PRIZE: Solid = solid(12.2, -91.0, 1.9, 1.9, 0.5);
pub const SOFAS: [Solid; 2] = [solid(-19.0, -101.2, 1.6, 1.6, 0.9), solid(-13.6, -102.4, 1.6, 1.6, 0.9)];

/// Everything that is in the way. Asked for at every step of every car and walker, so it is put together only once.
static ALL: LazyLock<Vec<Solid>> = LazyLock::new(|| {
    let stools = [STOOLS, POKER_STOOLS].concat().into_iter().map(|(x, s)| solid(x, s, 0.2, 0.2, 0.75));
    let parked = PARKED.map(|(kind, side, s)| solid(side * ROW, s, kind.spec().half_length, kind.spec().half_width, 1.4));
    let open = OPEN.map(|(kind, x, s, _)| solid(x, s, kind.spec().half_width, kind.spec().half_length, 1.4));
    let more = BEDS.into_iter().chain(POLES).chain(ARCH).chain(PORTS).chain(rails()).chain(BENCHES).chain([COFFEE, SCREEN, CUPS]).chain(ENDS).chain(PIERS).chain(LIGHTS).chain(ROPES).chain([BOSS, RIM]).chain(open);
    EDGES.into_iter().chain(PILLARS).chain([FOUNTAIN, PYLON, VALET, TABLE, POKER, BAR, CAGE, PRIZE]).chain(SOFAS).chain(PALMS).chain(SLOTS).chain(COLUMNS).chain(TUBS).chain(stools).chain(parked).chain(more).collect()
});

pub(crate) fn solids() -> impl Iterator<Item = Solid> {
    ALL.iter().copied()
}

/// How high somebody's view can be here without going through a ceiling.
pub fn ceiling(x: f32, s: f32) -> f32 {
    let (wide, from, to, high) = ATRIUM;
    if x.abs() < CANOPY.0 && (CANOPY.1..CANOPY.2).contains(&s) {
        CANOPY.3
    } else if !(FRONT..BACK).contains(&s) || x.abs() > ROOM {
        f32::MAX
    } else if s < FRONT + 0.8 {
        DOOR_HIGH
    } else if x.abs() < wide && (from..to).contains(&s) {
        high
    } else {
        HIGH
    }
}

/// The stool that somebody on foot is nearest to, if they can reach any. Those of poker come after the others.
pub fn stool(x: f32, s: f32) -> Option<usize> {
    let all = [STOOLS, POKER_STOOLS].concat();
    nearest((0..all.len()).map(|i| (i, all[i])), (x, s), 1.7)
}
