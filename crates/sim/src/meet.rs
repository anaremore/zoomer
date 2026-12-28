//! Car Meet: the parking lot of a mall by night, for looking at cars and for talking. `casino` is another place for it.
//!
//! There is nothing to win and no end, so no round here is on any leaderboard. The lot lies around the start grid, from
//! the street behind it to the front of the mall, as wide as `HALF`. Cars drive and break as anywhere, in any
//! direction, but nobody is thrown out or runs out of lives. What stands about is in `solids` and `PARKED`, all of it as solid as a wall.

use std::f32::consts::PI;

use crate::*;

/// The walls to the left and right, from the middle.
pub const HALF: f32 = 56.0;
/// The hedge towards the street, and the front of the mall.
pub const FROM: f32 = -256.0;
pub const TO: f32 = -100.0;
/// Nothing gets any further than this, wherever a wall may have let it through.
pub const END: f32 = TO + 2.0;

/// Something solid: its middle across and along, half as wide, half as long, and how high.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub x: f32,
    pub s: f32,
    pub half_width: f32,
    pub half_length: f32,
    pub high: f32,
}

pub(crate) const fn solid(x: f32, s: f32, half_width: f32, half_length: f32, high: f32) -> Solid {
    Solid { x, s, half_width, half_length, high }
}

/// The islands with the pumps, the shop behind them, and the sign with the prices.
pub const PUMPS: [Solid; 2] = [solid(29.0, -150.0, 0.8, 5.0, 2.2), solid(38.5, -150.0, 0.8, 5.0, 2.2)];
pub const SHOP: Solid = solid(51.0, -150.0, 5.0, 11.0, 4.6);
pub const PRICES: Solid = solid(22.0, -128.0, 1.3, 0.35, 9.0);
/// The feet of the lamps.
pub const LAMPS: [Solid; 6] = [
    solid(-19.0, -126.0, 0.55, 0.55, 9.0), solid(-19.0, -176.0, 0.55, 0.55, 9.0), solid(-19.0, -226.0, 0.55, 0.55, 9.0),
    solid(19.0, -176.0, 0.55, 0.55, 9.0), solid(19.0, -226.0, 0.55, 0.55, 9.0), solid(47.0, -176.0, 0.55, 0.55, 9.0),
];
/// Where the pizza comes from, and the music.
pub const TRUCK: Solid = solid(-34.0, -106.0, 3.6, 1.4, 3.2);
pub const BOOTH: Solid = solid(16.0, -104.5, 4.2, 1.6, 2.6);
/// Trees in tubs in front of the mall, and the bar across the way out.
pub const TUBS: [Solid; 4] =
    [solid(-20.0, -103.0, 1.4, 1.4, 1.2), solid(-9.5, -103.0, 1.4, 1.4, 1.2), solid(30.0, -103.0, 1.4, 1.4, 1.2), solid(44.0, -103.0, 1.4, 1.4, 1.2)];
/// Half as thick as that bar, at every meet that has one.
const BAR: f32 = 0.25;
const EDGES: [Solid; 4] =
    [solid(0.0, TO + 10.0, HALF + 4.0, 10.0, 14.0), solid(-31.5, FROM, 25.0, 0.7, 1.4), solid(31.5, FROM, 25.0, 0.7, 1.4), solid(0.0, FROM, 6.5, BAR, 1.1)];

/// The ring that is painted where people turn circles: its middle and how wide it is.
pub const RING: (f32, f32, f32) = (0.0, -141.0, 13.0);

/// Cars of others: which, on what side, and how far along. They stand in two rows with their noses to the middle, and
/// there is room for more between them.
pub const PARKED: [(CarKind, f32, f32); 33] = [
    (CarKind::Dogleg, -1.0, -248.0), (CarKind::Muscle, -1.0, -244.0), (CarKind::Coupe, -1.0, -236.0), (CarKind::Woodie, -1.0, -232.0),
    (CarKind::Pickup, -1.0, -224.0), (CarKind::Muscle, -1.0, -220.0), (CarKind::Taxi, -1.0, -216.0), (CarKind::Sedan, -1.0, -208.0),
    (CarKind::ShotCaller, -1.0, -204.0), (CarKind::Bogetta, -1.0, -200.0), (CarKind::Coupe, -1.0, -188.0), (CarKind::GolfCart, -1.0, -184.0),
    (CarKind::Van, -1.0, -180.0), (CarKind::Muscle, -1.0, -172.0), (CarKind::Albatross, -1.0, -168.0), (CarKind::Woodie, -1.0, -160.0),
    (CarKind::Dogleg, -1.0, -156.0), (CarKind::Sedan, -1.0, -148.0), (CarKind::Coupe, -1.0, -144.0), (CarKind::Pickup, -1.0, -136.0),
    (CarKind::Coupe, 1.0, -248.0), (CarKind::Pickup, 1.0, -244.0), (CarKind::Muscle, 1.0, -236.0), (CarKind::Sedan, 1.0, -232.0),
    (CarKind::IceCream, 1.0, -224.0), (CarKind::GolfCart, 1.0, -216.0), (CarKind::GolfCart, 1.0, -212.0), (CarKind::Bogetta, 1.0, -204.0),
    (CarKind::Dogleg, 1.0, -200.0), (CarKind::Woodie, 1.0, -192.0), (CarKind::Muscle, 1.0, -188.0), (CarKind::Coupe, 1.0, -120.0),
    (CarKind::Van, 1.0, -116.0),
];
/// The same for one out in the open: how far across and along, and which way it looks, 1 towards the mall.
pub const OPEN: [(CarKind, f32, f32, f32); 1] = [(CarKind::ShotCaller, 30.5, -216.8, 1.0)];
/// A car that is there for anybody to try, with nobody in it: like those in the open, and its paint as in `Vehicle::color`.
/// It is a vehicle like any other, only that it belongs to nobody.
pub type Lent = (CarKind, f32, f32, f32, u32);
pub const LENT: [Lent; 8] = [
    (CarKind::Muscle, -24.5, -216.8, 1.0, 5), (CarKind::Dogleg, -27.5, -216.8, 1.0, 4), (CarKind::Bogetta, -33.5, -216.8, 1.0, 0),
    (CarKind::Coupe, -21.5, -198.8, -1.0, 3), (CarKind::Pickup, -30.5, -198.8, -1.0, 2), (CarKind::Sedan, 24.5, -216.8, 1.0, 6),
    (CarKind::Woodie, 24.5, -198.8, -1.0, 3), (CarKind::Dogleg, 27.5, -198.8, -1.0, 2),
];
/// How far from the middle they stand, and how much room each one has along the wall.
pub const ROW: f32 = 51.0;
pub const SPACE: f32 = 4.0;

/// Where each player starts: two by two, with nothing of any lot in their way.
pub fn grid(slot: usize) -> (f32, f32) {
    (TEE_X + (slot % 2) as f32 * LANE_WIDTH, GRID - (slot / 2) as f32 * 13.0)
}

/// Everything that is in the way at a place for a meet. Nothing on any other road.
pub fn solids(road: Road) -> impl Iterator<Item = Solid> {
    let mall = (road == Road::CarMeet).then(mall).into_iter().flatten();
    let casino = (road == Road::Casino).then(casino::solids).into_iter().flatten();
    mall.chain(casino)
}

/// Whether a view from there is out in the open, with this much room around it.
pub fn is_clear(road: Road, p: Vec3, room: f32) -> bool {
    let inside = |b: Solid| p.y < b.high + room && (p.x - b.x).abs() < b.half_width + room && (p.s - b.s).abs() < b.half_length + room;
    p.y < ceiling(road, p.x, p.s) - room && !solids(road).any(inside)
}

/// How high somebody's view can be at a place for a meet without going through a ceiling.
pub fn ceiling(road: Road, x: f32, s: f32) -> f32 {
    match road {
        Road::Casino => casino::ceiling(x, s),
        _ => f32::MAX,
    }
}

/// Keeps whoever is this wide out of the street, whatever they fly over: it is the near side of the bar across the way
/// out. The bar and the hedges stop everybody else, but would push somebody who got past their middle on out, and nobody
/// comes back in from there. Takes and returns how far along they are and how fast they go that way.
pub(crate) fn off_street(road: Road, (s, vs): (f32, f32), room: f32) -> (f32, f32) {
    let from = room + match road {
        Road::CarMeet => FROM + BAR,
        Road::Casino => casino::FROM + BAR,
        _ => return (s, vs),
    };
    if s < from { (from, vs.max(0.0)) } else { (s, vs) }
}

/// What only cars can't get past.
pub(crate) fn gates(road: Road) -> &'static [Solid] {
    match road {
        Road::Casino => &[casino::GATE],
        _ => &[],
    }
}

fn mall() -> impl Iterator<Item = Solid> {
    let parked = PARKED.into_iter().map(|(kind, side, s)| {
        let spec = kind.spec();
        // They stand across.
        solid(side * ROW, s, spec.half_length, spec.half_width, 1.4)
    });
    let open = OPEN.into_iter().map(|(kind, x, s, _)| {
        let spec = kind.spec();
        solid(x, s, spec.half_width, spec.half_length, 1.4)
    });
    EDGES.into_iter().chain(PUMPS).chain([SHOP, PRICES, TRUCK, BOOTH]).chain(LAMPS).chain(TUBS).chain(parked).chain(open)
}

/// The cars that anybody can try. They are the first vehicles of a meet.
pub fn lent(road: Road) -> &'static [Lent] {
    match road {
        Road::CarMeet => &LENT,
        Road::Casino => &casino::LENT,
        _ => &[],
    }
}

/// Where one of them belongs.
pub fn home(road: Road, lent: usize) -> Option<Body> {
    let &(kind, x, s, way, _) = self::lent(road).get(lent)?;
    let yaw = if way > 0.0 { 0.0 } else { PI };
    Some(Car { x, s, yaw, ..Car::new(kind) }.body())
}

impl World {
    pub fn is_meet(&self) -> bool {
        self.road.is_meet()
    }

    /// What the player's own car is, wherever it stands.
    pub fn own_kind(&self) -> CarKind {
        self.traffic.vehicles[self.own(self.me.into()) as usize].kind.car()
    }

    /// Whether the player could have another car now: they sit in their own one and it stands, or they have left it.
    pub fn can_swap(&self) -> bool {
        let own = self.own(self.me.into());
        let parked = || self.loose_at(own as usize).is_some_and(|l| l.empty.is_some_and(|e| e.keeper.is_none()));
        let stands = || self.ride == own && self.car.speed.abs() < 2.0 && !self.car.is_overturned();
        self.is_meet() && self.phase == Phase::Playing && self.crashed <= 0.0 && if self.foot.is_some() { parked() } else { stands() }
    }

    /// Another car takes the place of the player's own, right where it stands and as good as new. See `can_swap`.
    pub fn swap_car(&mut self, kind: CarKind) {
        if self.foot.is_none() {
            self.car = Car { x: self.car.x, s: self.car.s, yaw: self.car.yaw, ..Car::new(kind) };
        }
        let own = self.own(self.me.into());
        self.mend(own, Damage::default());
        if self.ride == own {
            self.car.damage = Damage::default();
        }
        let paint = self.traffic.vehicles[own as usize].color;
        self.set_player(self.me.into(), kind, paint);
        self.refresh_ahead();
    }

    /// Nobody just drives through, and nothing begins: people are there or they come.
    pub(crate) fn open_meet(&mut self) {
        (self.go, self.phase) = (0, Phase::Playing);
        let lent = lent(self.road);
        // In front of those of the players, which always come last.
        let theirs = lent.iter().map(|&(kind, x, _, _, color)| Vehicle { kind: Kind::Own(kind), x, speed: 0.0, color, start: 0 });
        let all: Vec<Vehicle> = theirs.chain(self.traffic.vehicles.iter().filter(|v| matches!(v.kind, Kind::Own(_))).copied()).collect();
        self.traffic.vehicles = all.into();
        self.keep_traffic(|_| false);
        (0..lent.len()).for_each(|i| self.park(i));
        self.refresh_ahead();
    }

    /// One of the cars that anybody can try, where it belongs and as good as new.
    pub fn park(&mut self, lent: usize) {
        if let Some(body) = home(self.road, lent) {
            self.abandon(lent as u32, body, Damage::default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anybody_can_try_the_cars_that_are_lent() {
        for road in Road::MEETS {
            for (i, &(kind, ..)) in lent(road).iter().enumerate() {
                let mut w = World::new(3, 1000.0).with_road(road).with_car(CarKind::Taxi).with_slot(1);
                let (mine, home) = (w.own(1), home(road, i).unwrap());
                assert!(w.ride == mine && w.own_kind() == CarKind::Taxi);
                // They stay where they are until somebody comes.
                (0..TICK_RATE).for_each(|_| w.step(Input::default(), &mut Vec::new()));
                let there = w.vehicle(i).unwrap();
                assert!((there.x - home.x).abs().max((there.s - home.s).abs()) < 0.05, "{road:?} {kind:?} moves");
                w.get_out(&mut Vec::new());
                w.foot = Some(Walker::at(home.x, home.s - home.half_length - 0.6, 0.0));
                (0..30).for_each(|_| w.step(Input::default(), &mut Vec::new()));
                assert_eq!(w.at_hand(), Some(i as u32), "{road:?} {kind:?}");
                w.step(Input { door: true, ..Input::default() }, &mut Vec::new());
                (0..2 * TICK_RATE).for_each(|_| w.step(Input::default(), &mut Vec::new()));
                assert!(w.foot.is_none() && w.ride == i as u32 && w.car.kind == kind, "{road:?} {kind:?}");
                // It is only borrowed: nothing to win, and nothing to swap.
                assert!(w.earned().is_none() && !w.can_swap() && w.own_kind() == CarKind::Taxi);
                (0..TICK_RATE).for_each(|_| w.step(Input { throttle: 1.0, ..Input::default() }, &mut Vec::new()));
                assert!((w.car.x - home.x).abs().max((w.car.s - home.s).abs()) > 0.5, "{road:?} {kind:?} is stuck");
            }
        }
    }

    #[test]
    fn whoever_rides_along_goes_where_the_driver_goes() {
        let mut w = World::new(3, 1000.0).with_road(Road::CarMeet).with_slot(0);
        let (theirs, still) = (w.own(1), Body { x: 6.0, s: -150.0, ..w.car.body() });
        let go = |w: &mut World, input: Input, steps: u32| (0..steps).for_each(|_| w.step(input, &mut Vec::new()));
        let door = Input { door: true, ..Input::default() };
        w.get_out(&mut Vec::new());
        w.foot = Some(Walker::at(still.x + 2.0, still.s, 0.0));
        let drives = |w: &mut World, body: Body, seat: bool| w.driven = vec![Driven { vehicle: theirs, slot: 1, body, seat }];
        drives(&mut w, still, false);
        assert_eq!(w.lift_at_hand(), None, "they are full");
        drives(&mut w, Body { vs: 9.0, ..still }, true);
        assert_eq!(w.lift_at_hand(), None, "nobody jumps on");
        drives(&mut w, still, true);
        go(&mut w, door, 1);
        assert_eq!(w.rides_on(), Some(theirs));
        // Off they go, and nobody gets out on the way or falls over.
        for i in 0..2 * TICK_RATE {
            let s = still.s + i as f32 * 20.0 * DT;
            drives(&mut w, Body { s, vs: 20.0, ..still }, true);
            go(&mut w, door, 1);
            assert!(w.rides_on() == Some(theirs) && w.car.s == s);
        }
        let there = Body { s: still.s + 40.0, ..still };
        drives(&mut w, there, true);
        go(&mut w, Input::default(), 1);
        go(&mut w, door, 1);
        assert!(w.rides_on().is_none() && w.foot.is_some_and(|f| f.gap(&there) < REACH && f.x > there.x));
        // The same when the driver leaves, or has no seat for them any more.
        go(&mut w, door, 1);
        assert_eq!(w.rides_on(), Some(theirs));
        drives(&mut w, there, false);
        go(&mut w, Input::default(), 1);
        assert!(w.rides_on().is_none() && w.foot.is_some());
    }
}
