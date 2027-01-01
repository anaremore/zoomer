//! How a car stands: closer to the road or further from it, and with wheels that lean in at the top. Only for looks: `crates/sim` knows nothing
//! of it, and everybody drives the same. What it is on is another matter, see `tires` and `sim::Tires`.
//!
//! The car itself comes down, with everything that is on it and in it, and its wheels go up by as much in the car's
//! own space, so that they stay on the road. How far each car can go is in `fit`, and the test at the bottom of
//! this page asks the metal whether that is right. Lifted ones are the same the other way round: they come down by less
//! than nothing. See `lift` for their wheels and for what is under them.

use bevy::prelude::*;
pub use protocol::Tune;
use sim::{CarKind, PLAYERS, Road, Tires, World};

use crate::{
    art::Shape,
    bodywork::{self, HOUSING, Hull},
    fleet, garage, legends,
    lift::{self, Raise},
    rides,
    shop::Wear,
    track::{lying, on_road},
};

/// Tires come this close to the metal over them when the car leans on its springs. Then it rides up instead, as on the
/// rubber stops of a real one.
const GIVE: f32 = 0.02;
/// Between a tire and the metal.
const GAP: f32 = 0.012;
/// The lowest part of a car stays this far off the road.
const CLEAR: f32 = 0.02;
/// How far the front and the back wheels lean in at the top, in radians.
const LEANS: [[f32; 2]; 3] = [[0.0; 2], [0.05, 0.04], [0.15, 0.17]];

/// What a car has room for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// As low as it goes.
    pub slam: f32,
    /// How far the front and the back wheels stay inside of the fenders, by how much they lean.
    inside: [[f32; 2]; 3],
    /// As much higher as the housings over the front and the back wheels can get before they come through what is over them.
    rooms: [f32; 2],
    /// The lowest part of it that isn't a wheel, over the road.
    under: f32,
}

impl Fit {
    /// How much lower the car is at each of the first three heights.
    pub fn drop(&self, height: u8) -> f32 {
        [0.0, (self.slam * 50.0).round() / 100.0, self.slam][usize::from(height.min(2))]
    }
}

/// None for those that have nothing to tuck their wheels under.
pub fn fit(kind: CarKind) -> Option<Fit> {
    // As low as it goes, how far in the wheels stay, the room over its housings, and its lowest part. `how_low_they_go` finds them.
    let (slam, inside, rooms, under) = match kind {
        CarKind::Coupe => (0.06, [[0.0, 0.0], [0.0, 0.0], [0.0, 0.03]], [0.005, 0.031], 0.19),
        CarKind::Muscle => (0.05, [[0.0, 0.0], [0.0, 0.0], [0.0, 0.04]], [0.011, 0.016], 0.17),
        CarKind::Dogleg => (0.08, [[0.0, 0.0], [0.0, 0.0], [0.02, 0.0]], [0.0, 0.0], 0.11),
        CarKind::Pickup => (0.10, [[0.0, 0.0], [0.01, 0.0], [0.04, 0.01]], [0.0, 0.0], 0.21),
        CarKind::GolfCart => (0.04, [[0.0, 0.0], [0.0, 0.0], [0.0, 0.0]], [0.2, 0.008], 0.23),
        // Its front ones stay under the floor of the cabin, which `how_low_they_go` knows nothing of.
        CarKind::IceCream => (0.07, [[0.0, 0.0], [0.0, 0.0], [0.0, 0.0]], [0.016, 0.2], 0.30),
        CarKind::Bus => (0.08, [[0.0, 0.0], [0.0, 0.0], [0.0, 0.0]], [0.2, 0.2], 0.15),
        CarKind::Police => (0.07, [[0.03, 0.01], [0.06, 0.01], [0.08, 0.04]], [0.057, 0.099], 0.22),
        CarKind::Taxi => (0.06, [[0.0, 0.0], [0.01, 0.0], [0.05, 0.0]], [0.090, 0.139], 0.24),
        CarKind::Woodie => (0.07, [[0.0, 0.0], [0.02, 0.0], [0.03, 0.0]], [0.2, 0.2], 0.27),
        CarKind::Albatross => (0.04, [[0.05, 0.01], [0.07, 0.02], [0.10, 0.03]], [0.0, 0.0], 0.16),
        CarKind::Bogetta => (0.10, [[0.0, 0.0], [0.0, 0.0], [0.0, 0.0]], [0.0, 0.0], 0.17),
        CarKind::ShotCaller => (0.0, [[0.0, 0.05], [0.0, 0.06], [0.0, 0.09]], [0.130, 0.152], 0.14),
        _ => return None,
    };
    Some(Fit { slam, inside, rooms, under })
}

/// What a car is on, for whoever drives it or draws its wheels. In a match that is what the server says, see `Tune`.
pub fn tires(kind: CarKind, wear: Wear) -> Tires {
    if kind.is_bike() { Tires::Street } else { wear.tune().tires() }
}

/// How it is lifted, if it is.
pub fn raise(kind: CarKind, wear: Wear) -> Option<&'static Raise> {
    lift::of(kind).filter(|_| wear.tune().on(kind).height == Tune::LIFTED)
}

/// How a car stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sits {
    /// How much lower it is. Below zero for lifted ones.
    pub drop: f32,
    /// How far the front and the back wheels lean in, and how much further out they are.
    pub lean: [f32; 2],
    out: [f32; 2],
    /// How much higher they are, as one that leans stands on its edge.
    edge: [f32; 2],
    under: f32,
    /// How high the axles of a lifted one are.
    axles: f32,
}

impl Sits {
    /// With what is chosen, whoever sent it. Nothing happens to a car that can't.
    pub fn of(kind: CarKind, wear: Wear) -> Self {
        let tune = wear.tune().on(kind);
        match fit(kind) {
            // Their wheels have room as they are.
            Some(fit) if let Some(raise) = raise(kind, wear) => {
                let lean = LEANS[usize::from(tune.camber)];
                Self { drop: -raise.up, lean, out: [0.0; 2], edge: lean.map(|a| edge(a, raise.radius, raise.width)), under: fit.under, axles: raise.radius }
            }
            Some(fit) if tune.camber > 0 || tune.height > 0 && fit.slam > 0.0 => Self::with(kind, &fit, tune),
            _ => Self::default(),
        }
    }

    /// As high as chosen.
    fn with(kind: CarKind, fit: &Fit, tune: Tune) -> Self {
        let Tune { height, camber, .. } = tune.clamped();
        let chosen = fit.drop(height);
        let lean = LEANS[usize::from(camber)];
        // Nearly flush with the fenders, all the way for those that are slammed or lean a lot.
        let share = f32::max(lean[0] / LEANS[2][0], if fit.slam > 0.0 { chosen / fit.slam } else { 0.0 });
        let axles = garage::axles(kind);
        let out = std::array::from_fn(|i| {
            let (x, _, radius, width) = axles[i];
            let (sin, cos) = lean[i].sin_cos();
            (kind.spec().half_width - 0.015 - width / 2.0 * cos + radius * sin - fit.inside[usize::from(camber)][i] - x) * share
        });
        let edge: [f32; 2] = std::array::from_fn(|i| edge(lean[i], axles[i].2, axles[i].3));
        // Those stand higher in their fenders, and leave less room to come down.
        let drop = chosen.min(fit.slam - edge[0].max(edge[1])).max(0.0);
        Self { drop, lean, out, edge, under: fit.under, axles: 0.0 }
    }

    /// How much it gives on its springs, compared to others of its kind. Those of a low car are short, and those of a
    /// lifted one long.
    pub fn soft(&self) -> f32 {
        if self.drop < 0.0 {
            return 1.35;
        }
        1.0 - 0.6 * (self.drop / 0.08).clamp(0.0, 1.0)
    }

    /// How high over the road it leans on its springs.
    pub fn pivot(&self) -> f32 {
        self.axles
    }

    /// How much lower it is than its wheels want it to be, if it is that much lower than others. A lifted one takes them
    /// along when it rolls over.
    pub fn rides(&self, low: f32) -> f32 {
        if self.drop < 0.0 { self.drop } else { low }
    }

    /// How much lower it can be right now. `place` is where it would be as it came from the factory, `s` is about where that
    /// is along the road, and `presses` how far its springs push the body down onto a wheel.
    pub fn settle(&self, road: Road, kind: CarKind, place: &Transform, s: f32, presses: f32) -> f32 {
        if self.drop == 0.0 {
            return 0.0;
        }
        // Wheels that hang free of the road aren't pushed up. One on its roof is as it was.
        let up = place.up().dot(lying(road, s, 0.0) * Vec3::Y);
        if self.drop < 0.0 {
            return self.drop * (up / 0.3).clamp(0.0, 1.0);
        }
        let mut low = (self.drop - (presses - GIVE).max(0.0)) * ((up - 0.35) / 0.4).clamp(0.0, 1.0);
        // Over crests and up ramps no more than there is room under it.
        if road.hilly() || road == Road::PuttPalace {
            let long = kind.spec().half_length;
            for ahead in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                let p = *place * Vec3::new(0.0, self.under, -ahead * long);
                let (x, s) = on_road(road, p, s);
                let floor = if road == Road::PuttPalace { sim::putt::hole_at(s).floor(x, s) } else { road.floor(x, s) };
                low = low.min(p.y - road.elevation(s) - floor - CLEAR);
            }
        }
        low.max(0.0)
    }

    /// Where a wheel is on the car, from where it is on one that is `low` lower, and which way it leans. It turns and rolls in there.
    pub fn wheel(&self, home: Vec3, back: bool, low: f32) -> Transform {
        let (side, i) = (home.x.signum(), usize::from(back));
        Transform::from_translation(home + Vec3::new(side * self.out[i], low + self.edge[i], 0.0)).with_rotation(self.leans(home, back))
    }

    /// How much higher the housings over the front and the back wheels are, so that there is room for the wheels in them.
    fn rises(&self, kind: CarKind) -> [f32; 2] {
        let Some(fit) = fit(kind).filter(|_| *self != Self::default()) else { return [0.0; 2] };
        risen(kind, self.drop, &fit)
    }

    /// To be done after steering, and before rolling.
    pub fn leans(&self, home: Vec3, back: bool) -> Quat {
        Quat::from_rotation_z(home.x.signum() * self.lean[usize::from(back)])
    }
}

/// How much lower every player's own car is right now, which is less than `Sits::drop` where it has no room for that.
#[derive(Resource, Clone, Copy, Default)]
pub struct Lows {
    /// By the slots of those cars.
    all: [f32; PLAYERS],
    /// How much of that is only because they give on their springs at the moment.
    gives: [f32; PLAYERS],
    /// What comes on top of `scene::pose` for the player's own: how much lower it is, and how much less it leans.
    pub own: Transform,
}

impl Lows {
    pub fn of(&self, w: &World, vehicle: u32) -> f32 {
        vehicle.checked_sub(w.own(0)).and_then(|slot| self.all.get(slot as usize)).copied().unwrap_or(0.0)
    }

    pub fn set(&mut self, w: &World, vehicle: u32, low: f32, gives: f32) {
        if let Some(slot) = vehicle.checked_sub(w.own(0)).map(|slot| slot as usize).filter(|slot| *slot < PLAYERS) {
            (self.all[slot], self.gives[slot]) = (low + gives, gives);
        }
    }

    pub fn gives(&self, w: &World, vehicle: u32) -> f32 {
        vehicle.checked_sub(w.own(0)).and_then(|slot| self.gives.get(slot as usize)).copied().unwrap_or(0.0)
    }
}

/// Down by that much, in the car's own space.
pub fn down(low: f32) -> Transform {
    Transform::from_xyz(0.0, -low, 0.0)
}

/// How much higher the middle of a tire is when it leans that far. Its tread ends in a round shoulder.
fn edge(lean: f32, radius: f32, width: f32) -> f32 {
    let (sin, cos) = lean.sin_cos();
    [(1.0, 0.80), (0.965, 0.97)].map(|(r, across)| radius * r * cos + width / 2.0 * across * sin).into_iter().fold(radius, f32::max) - radius
}

fn risen(kind: CarKind, drop: f32, fit: &Fit) -> [f32; 2] {
    let (axles, housings) = (garage::axles(kind), housings(kind));
    std::array::from_fn(|i| housings.get(i).map_or(0.0, |h| (axles[i].2 * 2.0 + drop.max(0.0) + GAP + GIVE - h.high).clamp(0.0, fit.rooms[i])))
}

/// The top of the housing over a wheel, which one sees from the cabin: where it is along the car, how high, half its length,
/// and how far from the middle of the car it begins and ends.
#[derive(Clone, Copy)]
struct Housing {
    z: f32,
    high: f32,
    long: f32,
    wide: (f32, f32),
}

/// Over the front and over the back wheels. Some cars have none.
fn housings(kind: CarKind) -> Vec<Housing> {
    let of = |hull: &Hull, (z, r): (f32, f32), at: f32| {
        Housing { z: z + at, high: hull.housing(r), long: r * HOUSING.2, wide: (hull.half.0 * HOUSING.0, hull.half.0 * HOUSING.1) }
    };
    let hull = match kind {
        CarKind::GolfCart => return vec![of(&fleet::CART_NOSE, fleet::CART_NOSE.arches[0], -0.86), of(&fleet::CART_BACK, fleet::CART_BACK.arches[0], 0.68)],
        CarKind::Taxi => Some(&bodywork::SALOON),
        CarKind::Woodie => Some(&rides::WAGON),
        CarKind::ShotCaller => Some(&legends::caller::HULL),
        _ => fleet::hull(kind),
    };
    hull.map_or_else(Vec::new, |hull| hull.arches.map(|arch| of(hull, arch, 0.0)).into())
}

/// The car with more room around its wheels, as low ones have it: the housings go up as far as the rest comes down.
/// Lifted ones have larger wheels, and those more room to turn.
pub fn roomy(shape: Shape, kind: CarKind, sits: &Sits) -> Shape {
    if let Some(raise) = lift::of(kind).filter(|_| sits.drop < 0.0) {
        return wider(shape, kind, raise);
    }
    let rises = sits.rises(kind);
    if rises == [0.0; 2] {
        return shape;
    }
    let all: Vec<_> = housings(kind).into_iter().zip(rises).collect();
    shape.moved(|p| all.iter().find(|(h, _)| h.has(p)).map_or(p, |(_, rise)| p + Vec3::Y * rise))
}

fn wider(shape: Shape, kind: CarKind, raise: &Raise) -> Shape {
    let (hull, front) = if kind == CarKind::GolfCart { (&fleet::CART_NOSE, -0.86) } else { (fleet::hull(kind).expect("a pickup has one"), fleet::hull(kind).map_or(0.0, |h| h.arches[0].0)) };
    let (r, axles) = (hull.arches[0].1, garage::axles(kind));
    shape.moved(|p| {
        // The wall behind a front wheel, and the edge of the floor below it, which goes on to both ends of the car.
        let wall = (p.z - front).abs() < r * 1.14 && (hull.sill - 1e-3..hull.axle + r + 0.06).contains(&p.y) && (p.x.abs() - hull.well(p.y)).abs() < 1e-3;
        let floor = (hull.sill - 1e-3..hull.sill + 0.021).contains(&p.y) && (p.x.abs() - hull.well(0.0)).abs() < 1e-3;
        if wall || floor {
            return p - Vec3::X * p.x.signum() * raise.well;
        }
        let far = axles.iter().map(|a| p.z - a.1).min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or_default();
        let low = ((hull.axle + r * 0.5 - p.y) / (r * 0.4)).clamp(0.0, 1.0) * ((p.x.abs() / hull.half.0 - 0.75) / 0.1).clamp(0.0, 1.0);
        p + Vec3::Z * far.signum() * raise.arch * low * ((0.6 - (far.abs() / r - 0.92).abs()) / 0.45).clamp(0.0, 1.0)
    })
}

impl Housing {
    /// Whether this is one of its corners.
    fn has(&self, p: Vec3) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        near(p.y, self.high) && near((p.z - self.z).abs(), self.long) && (near(p.x.abs(), self.wide.0) || near(p.x.abs(), self.wide.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As far as the front wheels turn.
    const LOCK: f32 = 0.66;

    /// The metal around a wheel: what looks up, and what looks to the side.
    struct Metal {
        up: Vec<[Vec3; 3]>,
        out: Vec<[Vec3; 3]>,
    }

    /// What is around the front and the back wheel on the right.
    fn near(kind: CarKind) -> [Metal; 2] {
        let (shape, housings) = (garage::loaded(kind, garage::paint(kind)), housings(kind));
        garage::axles(kind).map(|(_, z, r, _)| {
            let any = |at: &[Vec3; 3], is: &dyn Fn(Vec3) -> bool| at.iter().any(|p| is(*p));
            let faces = shape.faces().map(|f| f.at).filter(|at| !housings.iter().any(|h| at.iter().all(|p| h.has(*p)))).filter(|at| {
                any(at, &|p| p.x > 0.3) && any(at, &|p| p.y > r * 0.8) && any(at, &|p| p.z > z - r * 1.3) && any(at, &|p| p.z < z + r * 1.3)
            });
            let faces: Vec<_> = faces.map(|t| (t, (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero())).collect();
            let those = |is: &dyn Fn(Vec3) -> bool| faces.iter().filter(|f| is(f.1)).map(|f| f.0).collect();
            Metal { up: those(&|n| n.y > 0.25), out: those(&|n| n.x > 0.25) }
        })
    }

    /// The value at a point in a triangle, from those at its corners.
    fn across([a, b, c]: [Vec2; 3], values: [f32; 3], p: Vec2) -> Option<f32> {
        let all = (b - a).perp_dot(c - a);
        if all.abs() < 1e-7 {
            return None;
        }
        let (u, v) = ((p - a).perp_dot(c - a) / all, (b - a).perp_dot(p - a) / all);
        (u >= 0.0 && v >= 0.0 && u + v <= 1.0).then(|| values[0] + (values[1] - values[0]) * u + (values[2] - values[0]) * v)
    }

    /// How high the metal is over a tire of that radius. The housing doesn't count, it grows.
    fn above(metal: &Metal, p: Vec3, radius: f32) -> Option<f32> {
        metal.up.iter()
            .filter_map(|t| across(t.map(|c| Vec2::new(c.x, c.z)), t.map(|c| c.y), Vec2::new(p.x, p.z)))
            .filter(|y| (radius * 1.3..radius * 2.0 + 0.22).contains(y)).reduce(f32::max)
    }

    /// How far out the metal goes at that height. What is further in is the wall behind the wheel.
    fn beside(metal: &Metal, p: Vec3, skin: f32) -> Option<f32> {
        metal.out.iter()
            .filter_map(|t| across(t.map(|c| Vec2::new(c.z, c.y)), t.map(|c| c.x), Vec2::new(p.z, p.y)))
            .filter(|x| (skin - 0.07..skin + 0.06).contains(x)).reduce(f32::max)
    }

    /// A lifted car keeps all that is under it, and its own metal, out of tires that are turned and lean, and what is
    /// under it off the road. How deep the worst of it is in there, for each axle.
    fn deepest(kind: CarKind, raise: &Raise, sits: &Sits) -> Vec<String> {
        let (under, body) = (raise.under(kind), roomy(garage::body(kind, garage::paint(kind)), kind, sits));
        // Between their corners as well, as many faces are longer than a tire.
        let points: Vec<_> = under.faces().map(|f| (f.at, true)).chain(body.faces().map(|f| (f.at, false))).flat_map(|(t, below)| {
            (0..=12).flat_map(move |a| (0..=12 - a).map(move |b| (t[0] + (t[1] - t[0]) * (a as f32 / 12.0) + (t[2] - t[0]) * (b as f32 / 12.0), below)))
        }).collect();
        let low = under.points().map(|p| p.y).fold(f32::MAX, f32::min);
        assert!(low + raise.up > 0.12, "{kind:?}: {low} is close to the road");
        // The shoulders of the coarsest tread are round, see `tires`.
        let shoulder = |t: f32| if t < 0.80 { 1.0 } else if t < 0.97 { 1.0 - (t - 0.80) * 0.206 } else { 0.965 - (t - 0.97) * 2.17 };
        garage::axles(kind).into_iter().enumerate().flat_map(|(i, (_, z, ..))| (-4..=4).filter(move |turn| i == 0 || *turn == 0).map(move |turn| (i, z, turn))).filter_map(|(i, z, turn)| {
            let at = sits.wheel(Vec3::new(raise.apart, raise.radius, z), i == 1, sits.drop);
            let wheel = at.with_rotation(Quat::from_rotation_y(turn as f32 / 4.0 * LOCK) * at.rotation).compute_affine().inverse();
            let half = raise.width / 2.0;
            points.iter().filter_map(|(p, below)| {
                let q = wheel.transform_point3(*p);
                let (across, out) = (q.x.abs() / half, q.yz().length());
                // What is around the axle is in the wheel, as it holds that.
                let holds = out < raise.radius * 0.6;
                // The back wheels of the pickup come up through its floor, at any height.
                let floor = i == 1 && p.x < raise.apart + 0.02;
                (across < 1.0 && !holds && !floor).then(|| ((raise.radius * shoulder(across) - out).min(half - q.x.abs()), p, below))
            }).max_by(|a, b| a.0.total_cmp(&b.0)).filter(|worst| worst.0 > 0.006).map(|(deep, p, below)| format!("{kind:?}, axle {i} turned {turn}: {deep:.3} at {p:.2?}, under it {below}"))
        }).collect()
    }

    /// Whether the front or the back wheel fits in there, however far it is turned.
    fn fits(metal: &Metal, kind: CarKind, sits: &Sits, back: bool, rise: f32) -> bool {
        let housing = housings(kind).get(usize::from(back)).copied();
        let (x, z, radius, width) = garage::axles(kind)[usize::from(back)];
        let (at, skin) = (sits.wheel(Vec3::new(x, radius, z), back, sits.drop), kind.spec().half_width);
        (-4..=4).filter(|turn| !back || *turn == 0).all(|turn| {
            let turned = Quat::from_rotation_y(turn as f32 / 4.0 * LOCK) * at.rotation;
            (0..51).all(|i| {
                let a = ((i / 3 * 10) as f32 - 80.0).to_radians();
                let p = at.translation + turned * Vec3::new((i % 3 - 1) as f32 * width / 2.0, radius * a.cos(), radius * a.sin());
                let (side, over) = (beside(metal, p, skin), above(metal, p.with_x(p.x.max(x - 0.02)), radius));
                // Nobody sees a housing that is under the bonnet.
                side.is_none_or(|x| p.x + GAP < x) && over.is_none_or(|y| p.y + GAP + GIVE < y) && (over.is_some() || housing.is_none_or(|h| p.x > h.wide.1 || (p.z - h.z).abs() > h.long || p.y + GAP < h.high + rise))
            })
        })
    }

    #[test]
    fn no_tire_goes_through_the_metal_however_a_car_stands() {
        std::thread::scope(|all| CarKind::GARAGE.into_iter().filter_map(|k| Some((k, fit(k)?))).for_each(|(kind, _)| _ = all.spawn(move || {
            let near = near(kind);
            // The first one is how it was built.
            for (height, camber) in (1..9).map(|i| (i / 3, i % 3)) {
                let sits = Sits::of(kind, Wear::default().tuned(Tune { height, camber, tires: 0 }));
                for i in 0..2 {
                    let fits = sits == Sits::default() || fits(&near[i], kind, &sits, i == 1, sits.rises(kind)[i]);
                    assert!(fits, "{kind:?} at height {height} and camber {camber}, axle {i}");
                }
                assert!(sits.drop == 0.0 || sits.under - sits.drop >= CLEAR, "{kind:?} touches the road");
            }
            for camber in (0..3).filter(|_| Tune::lifts(kind)) {
                let wear = Wear::default().tuned(Tune { height: Tune::LIFTED, camber, tires: 0 });
                let deep = deepest(kind, raise(kind, wear).unwrap(), &Sits::of(kind, wear));
                assert!(deep.is_empty(), "lifted, at camber {camber}: {deep:#?}");
            }
        })));
    }

    #[test]
    fn whatever_somebody_sends_is_a_way_to_stand() {
        let wild = Wear::default().tuned(Tune { height: 255, camber: 77, tires: 4 });
        assert_eq!(wild.tune(), Tune { height: 3, camber: 2, tires: 0 });
        for kind in CarKind::GARAGE {
            assert_eq!(Sits::of(kind, Wear::default()), Sits::default());
            assert!(!kind.is_bike() || Sits::of(kind, wild) == Sits::default());
        }
    }

    /// Finds the numbers for `fit` when a car has changed: `cargo test -p zoomer how_low -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn how_low_they_go() {
        std::thread::scope(|all| CarKind::GARAGE.into_iter().filter(|k| !k.is_bike()).for_each(|kind| _ = all.spawn(move || {
            let mut said = String::new();
            let (near, body) = (near(kind), garage::body(kind, garage::paint(kind)));
            let under = body.points().filter(|p| p.x.abs() < kind.spec().half_width * 0.6).map(|p| p.y).fold(f32::MAX, f32::min);
            let edge = body.points().map(|p| p.y).fold(f32::MAX, f32::min);
            let rooms = [0, 1].map(|i| housings(kind).get(i).map_or(0.0, |h| {
                let spots = (0..=6).flat_map(|x| (-6..=6).map(move |z| (x as f32 / 6.0, z as f32 / 6.0)));
                let over = spots.filter_map(|(x, z)| {
                    above(&near[i], Vec3::new(h.wide.0 + (h.wide.1 - h.wide.0) * x, 0.0, h.z + h.long * z), garage::axles(kind)[i].2)
                });
                (over.fold(f32::MAX, f32::min) - 0.006 - h.high).clamp(0.0, 0.2)
            }));
            said += &format!("{kind:?}: under {under:.3}, edge {edge:.3}, rooms {rooms:.3?}\n");
            for slam in (0..=11).rev().map(|cm| cm as f32 / 100.0) {
                let least = |height: u8, camber: u8, i: usize| (0..=12).map(|cm| cm as f32 / 100.0).find(|inside| {
                    let mut fit = Fit { slam, inside: [[0.0; 2]; 3], rooms, under };
                    fit.inside[usize::from(camber)][i] = *inside;
                    let sits = Sits::with(kind, &fit, Tune { height, camber, tires: 0 });
                    fits(&near[i], kind, &sits, i == 1, risen(kind, sits.drop, &fit)[i])
                });
                let all = [0, 1, 2].map(|height| [0, 1, 2].map(|camber| [0, 1].map(|i| least(height, camber, i).map_or(-1, |m| (m * 100.0).round() as i32))));
                said += &format!("  {slam:.2} {all:?}\n");
            }
            println!("{said}");
        })));
    }
}
