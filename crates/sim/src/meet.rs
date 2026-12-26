//! Car Meet: the parking lot of a mall by night, for looking at cars and for talking. `casino` is another place for it.
//!
//! There is nothing to win and no end, so no round here is on any leaderboard. The lot lies around the start grid, from
//! the street behind it to the front of the mall, as wide as `HALF`. Cars drive and break as anywhere, in any
//! direction, but nobody is thrown out or runs out of lives. What stands about is in `SOLIDS` and `PARKED`, all of it as solid as a wall.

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
/// The same for those out in the open: how far across and along, and which way they look, 1 towards the mall.
pub const OPEN: [(CarKind, f32, f32, f32); 9] = [
    (CarKind::Muscle, -24.5, -216.8, 1.0), (CarKind::Dogleg, -27.5, -216.8, 1.0), (CarKind::Bogetta, -33.5, -216.8, 1.0),
    (CarKind::Coupe, -21.5, -198.8, -1.0), (CarKind::Pickup, -30.5, -198.8, -1.0), (CarKind::Sedan, 24.5, -216.8, 1.0),
    (CarKind::ShotCaller, 30.5, -216.8, 1.0), (CarKind::Woodie, 24.5, -198.8, -1.0), (CarKind::Dogleg, 27.5, -198.8, -1.0),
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
    mall.chain(casino).chain((road == Road::DriveIn).then(drive_in::solids).into_iter().flatten()).chain((road == Road::Rooftop).then(rooftop::solids).into_iter().flatten())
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
        Road::DriveIn => drive_in::ceiling(x, s),
        Road::Rooftop => rooftop::ceiling(x, s),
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
        Road::DriveIn => drive_in::FROM + BAR,
        Road::Rooftop => rooftop::FROM,
        _ => return (s, vs),
    };
    if s < from { (from, vs.max(0.0)) } else { (s, vs) }
}

/// What only cars can't get past.
pub(crate) fn gates(road: Road) -> &'static [Solid] {
    match road {
        Road::Casino => &[casino::GATE],
        Road::DriveIn => &drive_in::GATES,
        Road::Rooftop => &rooftop::GATES,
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
        self.keep_traffic(|_| false);
        self.refresh_ahead();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lot(road: Road) -> World {
        let mut w = World::with_mode(1, SPACINGS[NO_TRAFFIC as usize], Mode::Race).with_road(road).with_harm(Harm::Normal).with_car(CarKind::Coupe);
        while w.phase != Phase::Playing {
            w.step(Input::default(), &mut Vec::new());
        }
        w
    }

    /// How deep a place is in something solid.
    fn inside(road: Road, x: f32, s: f32) -> f32 {
        let deep = |b: Solid| (b.half_width - (x - b.x).abs()).min(b.half_length - (s - b.s).abs());
        solids(road).map(deep).fold(f32::MIN, f32::max)
    }

    #[test]
    fn everybody_starts_with_room_around_them_and_nothing_stands_in_anything_else() {
        for road in Road::MEETS {
            for slot in 0..PLAYERS {
                let (x, s) = grid(slot);
                assert!(inside(road, x, s) < -4.0, "{road:?} {slot}");
            }
            // Stools are allowed at their table.
            let edges = match road {
                Road::Casino => casino::EDGES.len(),
                Road::DriveIn => drive_in::EDGES.len(),
                Road::Rooftop => rooftop::EDGES.len(),
                _ => EDGES.len(),
            };
            let all: Vec<_> = solids(road).skip(edges).filter(|b| b.half_width > 0.21).collect();
            for (i, a) in all.iter().enumerate() {
                for b in &all[i + 1..] {
                    let gap = ((a.x - b.x).abs() - a.half_width - b.half_width).max((a.s - b.s).abs() - a.half_length - b.half_length);
                    // Nobody gets into a gap that narrow, let alone gets stuck there.
                    assert!(gap > 0.5 || (0.05..0.15).contains(&gap), "{a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn nobody_gets_out_of_the_lot_or_into_what_stands_there() {
        for (road, from, to) in [(Road::CarMeet, FROM, TO), (Road::Casino, casino::FROM, casino::POSTS), (Road::DriveIn, drive_in::FROM, drive_in::RAIL), (Road::Rooftop, rooftop::FROM, rooftop::TO)] {
            for way in 0..24 {
                let mut w = lot(road);
                let mut events = Vec::new();
                w.car.yaw = way as f32 * std::f32::consts::TAU / 24.0;
                for i in 0..20 * TICK_RATE {
                    let steer = ((i / 300 + way) % 3) as f32 - 1.0;
                    w.step(Input { throttle: 1.0, boost: true, steer: steer * 0.3, ..Input::default() }, &mut events);
                    assert!(w.car.x.abs() < HALF && (from..to).contains(&w.car.s), "{road:?} {way}: {} {}", w.car.x, w.car.s);
                    assert!(inside(road, w.car.x, w.car.s) < 0.0, "{road:?} {way}: {} {}", w.car.x, w.car.s);
                }
                assert_eq!((w.phase, w.life, w.deaths), (Phase::Playing, Life::Alive, 0));
            }
        }
    }

    #[test]
    fn cars_break_at_a_meet_but_nobody_dies_of_it() {
        let mut w = lot(Road::CarMeet);
        (w.car.x, w.car.s, w.car.speed) = (0.0, TO - 12.0, 55.0);
        let mut events = Vec::new();
        for _ in 0..3 * TICK_RATE {
            w.step(Input::default(), &mut events);
        }
        assert!(events.contains(&Event::Crash) && !w.car.damage.is_whole());
        // On its wheels again, right there.
        assert!(w.life == Life::Alive && w.foot.is_none() && w.crashed <= 0.0 && w.car.s > TO - 12.0, "{:?} at {}", w.life, w.car.s);
        w.car.speed = 0.0;
        assert!(w.can_swap());
        w.swap_car(CarKind::Muscle);
        assert!(w.car.damage.is_whole());
        // On its roof with a dead engine it still gets back on its wheels.
        w.car.damage.set(Part::Engine, damage::WORST);
        w.car = w.car.tilted(0.0, Tilt { roll: 3.1, ..Tilt::default() });
        for _ in 0..4 * TICK_RATE {
            w.step(Input::default(), &mut events);
        }
        assert!(!w.car.is_overturned() && w.crashed <= 0.0 && w.disabled() && w.can_swap());
    }

    #[test]
    fn nobody_is_lost_in_the_street() {
        for (road, from) in [(Road::CarMeet, FROM), (Road::Casino, casino::FROM), (Road::DriveIn, drive_in::FROM), (Road::Rooftop, rooftop::FROM)] {
            for x in [0.0, 9.0, 16.0] {
                // Knocked over whatever stands there.
                let mut w = lot(road);
                w.step(Input { door: true, ..Input::default() }, &mut Vec::new());
                let mut foot = foot::Walker::at(x, from + 3.0, 0.0);
                foot.knock(0.0, -20.0, 8.5);
                w.foot = Some(foot);
                for _ in 0..3 * TICK_RATE {
                    w.step(Input::default(), &mut Vec::new());
                    let s = w.foot.expect("still on foot").s;
                    assert!(s > from, "{road:?} {x}: {s}");
                }
            }
            // A car that flies over it, with somebody in it and without.
            let mut w = lot(road);
            (w.car.x, w.car.s, w.car.yaw, w.car.speed) = (9.0, from + 6.0, std::f32::consts::PI, 25.0);
            w.car.fall = Fall { y: 5.0, rise: 2.0 };
            let mut other = lot(road);
            let body = Body { x: 9.0, y: 5.0, s: from + 6.0, vs: -25.0, ..other.car.body() };
            other.foot = Some(foot::Walker::at(0.0, -140.0, 0.0));
            other.abandon(other.ride, body, Damage::default());
            for _ in 0..4 * TICK_RATE {
                w.step(Input::default(), &mut Vec::new());
                other.step(Input::default(), &mut Vec::new());
                let empty = other.vehicle(other.ride as usize).expect("it is there").s;
                assert!(w.car.s >= from && empty >= from, "{road:?}: {} {empty}", w.car.s);
            }
            // And it doesn't stay stuck in the hedge.
            let b = other.vehicle(other.ride as usize).expect("it is there");
            assert!(b.s - b.half_length > from - 0.1, "{road:?}: {}", b.s);
        }
    }

    #[test]
    fn nobody_gets_out_through_a_wall() {
        let quarter = std::f32::consts::FRAC_PI_2;
        // With the driver's door against it: where the wall is, and on which side of the car.
        let walls = [
            (Road::CarMeet, 0.0, FROM + BAR, -1.0), (Road::Casino, 0.0, casino::FROM + BAR, -1.0), (Road::DriveIn, 0.0, drive_in::FROM + BAR, -1.0),
            (Road::Rooftop, 0.0, rooftop::FROM, -1.0), (Road::Casino, 20.0, casino::FRONT, 1.0),
        ];
        for (road, x, wall, side) in walls {
            let mut w = lot(road);
            let s = wall - side * (w.car.body().half_width + 0.02);
            (w.car.x, w.car.s, w.car.yaw, w.car.speed) = (x, s, side * quarter, 0.0);
            for i in 0..TICK_RATE {
                w.step(Input { door: i == 0, ..Input::default() }, &mut Vec::new());
                let foot = w.foot.expect("got out");
                assert!((wall - foot.s) * side > 0.0, "{road:?} {x}: {}", foot.s);
            }
        }
    }

    #[test]
    fn one_walks_into_the_casino_and_up_to_the_table_but_no_car_does() {
        let mut w = lot(Road::Casino);
        (w.car.x, w.car.s) = (3.0, -135.0);
        let mut events = Vec::new();
        for _ in 0..6 * TICK_RATE {
            w.step(Input { throttle: 1.0, ..Input::default() }, &mut events);
        }
        assert!(w.car.s < casino::POSTS, "{}", w.car.s);
        for i in 0..8 * TICK_RATE {
            w.step(Input { door: i == TICK_RATE, ..Input::default() }, &mut events);
        }
        let mut foot = w.foot.expect("got out");
        assert!(foot.s < casino::POSTS + 3.0, "{}", foot.s);
        (foot.x, foot.s) = (1.0, casino::POSTS - 1.0);
        for _ in 0..2000 {
            foot.s += 0.02;
            studio::keep_off_boards(&mut foot, w.road, w.tick);
        }
        assert_eq!(casino::stool(foot.x, foot.s), Some(2), "{} {}", foot.x, foot.s);
    }

    #[test]
    fn nobody_squeezes_through_where_two_walls_meet() {
        // Where the front of the casino ends and the building beside it begins.
        let through = |s: f32| s > casino::FRONT;
        for kind in [CarKind::GolfCart, CarKind::Truck] {
            for n in 0..160 {
                let mut w = lot(Road::Casino).with_car(kind);
                while w.phase != Phase::Playing {
                    w.step(Input::default(), &mut Vec::new());
                }
                let (across, turned) = ((n % 16) as f32 / 7.5 - 1.0, (n / 16) as f32 / 4.5 - 1.0);
                (w.car.x, w.car.s, w.car.yaw, w.car.speed) = (casino::ROOM + across, casino::FRONT - 9.0, -turned * 0.3, 12.0);
                for _ in 0..3 * TICK_RATE {
                    w.step(Input { throttle: 1.0, boost: true, ..Input::default() }, &mut Vec::new());
                    assert!(!through(w.car.s), "{kind:?} {n}: {} {}", w.car.x, w.car.s);
                }
            }
        }
        // And nobody's car rolls in by itself.
        let mut w = lot(Road::Casino);
        (w.car.x, w.car.s, w.car.yaw) = (0.0, casino::POSTS - 7.0, 0.0);
        let body = Body { vs: 14.0, ..w.car.body() };
        w.foot = Some(foot::Walker::at(0.0, -140.0, 0.0));
        w.abandon(w.ride, body, Damage::default());
        for _ in 0..4 * TICK_RATE {
            w.step(Input::default(), &mut Vec::new());
            assert!(w.vehicle(w.ride as usize).expect("it is there").s < casino::POSTS);
        }
    }
}
