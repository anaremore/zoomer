//! What comes off a car when it is wrecked: its own bumpers, and its own doors with whatever is on them. Those without either
//! lose something else that they have.

use bevy::prelude::*;
use sim::{CarKind, Kind, Part};

use crate::{
    art::{Facet, Rgb, Shape, is_paint},
    bodywork::{self, Hull, v},
    cabins::{Cabin, Make},
    cart,
    doors::{self, Door, Way},
    fleet,
    legends::{albatross, bogetta, caller},
    plate,
    rides::{self, LARGER},
    rough::crew,
    scene::DARK,
};

/// Whose parts these are. Some of what drives on the road is not made like others of its kind.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort {
    Of(CarKind),
    /// One of the club's.
    Lowrider,
    /// One of the larger golf carts of the film studio.
    LargeCart,
    /// Loses nothing of its own.
    Other,
}

impl From<Cabin> for Sort {
    fn from(cabin: Cabin) -> Self {
        match cabin.make {
            Make::Lowrider(_) => Self::Lowrider,
            Make::Cart => Self::LargeCart,
            _ => Self::Of(cabin.kind),
        }
    }
}

/// A bumper is a few strips that follow the outline of the car, as in `Hull::band`: the outline, where its middle is, how far
/// from that the bumper begins, and for each strip its heights and how far it stands out.
struct Bumper(&'static Hull, f32, f32, &'static [((f32, f32), f32)]);

/// The one at the back of a truck is a beam under the trailer.
const BEAM: (Vec3, Vec3) = (Vec3::new(-1.24, 0.57, 7.41), Vec3::new(1.24, 0.75, 7.56));

impl Sort {
    /// What stands on the road says by its shape what it is.
    pub fn of(kind: Kind, whole: &Shape) -> Self {
        match kind {
            Kind::Dumper => Self::Other,
            Kind::Car => {
                if whole.bounds().1.z < 1.9 {
                    Self::LargeCart
                } else if {
                    let strips = Self::Lowrider.strips(Part::Nose);
                    whole.faces().any(|f| Self::Lowrider.is_own(Part::Nose, &strips, &f))
                } {
                    Self::Lowrider
                } else {
                    Self::Of(CarKind::Sedan)
                }
            }
            _ => Self::Of(kind.car()),
        }
    }

    /// `(half width, height, half length)`, of the car itself and not of the room it takes on the road.
    pub fn size(self, kind: Kind) -> (f32, f32, f32) {
        if self != Self::LargeCart {
            return kind.size();
        }
        let (w, h, l) = Kind::Own(CarKind::GolfCart).size();
        (w * LARGER, h * LARGER, l * LARGER)
    }

    pub fn is_cart(self) -> bool {
        matches!(self, Self::Of(CarKind::GolfCart) | Self::LargeCart)
    }

    /// How large it is for one of its make.
    pub fn scale(self) -> f32 {
        if self == Self::LargeCart { LARGER } else { 1.0 }
    }

    fn bumper(self, part: Part) -> Option<Bumper> {
        let kind = match self {
            Self::Lowrider => return Some(Bumper(&crew::BOAT, 0.0, 1.95, &[((0.30, 0.46), 0.075)])),
            Self::Of(kind) => kind,
            _ => return None,
        };
        let hull = |from: f32, strips: &'static [((f32, f32), f32)]| fleet::hull(kind).map(|h| Bumper(h, 0.0, from, strips));
        match (kind, part) {
            (CarKind::Coupe, Part::Nose) => hull(1.86, &[((0.36, 0.56), 0.055), ((0.345, 0.375), 0.065)]),
            (CarKind::Coupe, _) => hull(1.86, &[((0.40, 0.60), 0.055), ((0.345, 0.375), 0.065)]),
            (CarKind::Muscle, _) => hull(2.1, &[((0.38, 0.52), 0.06)]),
            (CarKind::Police, _) => hull(2.08, &[((0.36, 0.52), 0.07), ((0.505, 0.525), 0.075)]),
            (CarKind::Pickup, _) => hull(2.42, &[((0.46, 0.68), 0.09)]),
            (CarKind::Dogleg, _) => hull(1.95, &[((0.34, 0.52), 0.05)]),
            (CarKind::IceCream, _) => hull(2.25, &[((0.34, 0.52), 0.08)]),
            (CarKind::Bus, _) => hull(4.70, &[((0.42, 0.66), 0.09)]),
            (CarKind::Taxi | CarKind::Sedan, _) => Some(Bumper(&bodywork::SALOON, 0.0, 1.86, &[((0.34, 0.50), 0.07)])),
            (CarKind::Van, _) => Some(Bumper(&bodywork::VAN, 0.0, 2.3, &[((0.38, 0.56), 0.07), ((0.44, 0.50), 0.082)])),
            (CarKind::Woodie, _) => Some(Bumper(&rides::WAGON, 0.0, 2.12, &[((0.33, 0.47), 0.08)])),
            (CarKind::ShotCaller, _) => Some(Bumper(&caller::HULL, 0.0, 2.45, &[((0.32, 0.48), 0.085)])),
            (CarKind::Truck, Part::Nose) => Some(Bumper(&bodywork::CAB, -6.3, 0.6, &[((0.50, 0.84), 0.10)])),
            _ => None,
        }
    }

    /// The strips of a bumper, or what is under them if they stand out only `flat`.
    fn strips_out(self, part: Part, flat: Option<f32>, color: Rgb) -> Shape {
        let mut m = Shape::new();
        let Some(Bumper(hull, middle, from, strips)) = self.bumper(part) else { return m };
        let end = -part.place().1.signum();
        for &(y, out) in strips {
            hull.band(&mut m, y, flat.unwrap_or(out), |z| z * end > from, color);
        }
        m.mirrored();
        let mut there = Shape::new();
        there.add(&m, Transform::from_xyz(0.0, 0.0, middle));
        there
    }

    fn strips(self, part: Part) -> Strips {
        // On a lifted pickup whatever is near a wheel is a little further from it, see `tuning::roomy`.
        let flat = if self == Self::Of(CarKind::Pickup) { v(1.0, 1.0, 0.04) } else { Vec3::ONE };
        let mut it = Strips { flat, all: Vec::new(), across: vec![Vec::new(); 28] };
        for f in self.strips_out(part, None, 0).faces() {
            let at = f.at.map(|p| p * flat);
            let (low, high) = (at[0].min(at[1]).min(at[2]) - Strips::APART, at[0].max(at[1]).max(at[2]) + Strips::APART);
            for column in it.across.iter_mut().take(Strips::column(high.x) + 1).skip(Strips::column(low.x)) {
                column.push(it.all.len());
            }
            it.all.push((at, low, high));
        }
        it
    }

    /// Whether a face belongs to a bumper. Plates are let into some of them, so it may be only a piece of what it was.
    fn is_own(self, part: Part, strips: &Strips, f: &Facet) -> bool {
        if (self, part) == (Self::Of(CarKind::Truck), Part::Tail) {
            return f.at.iter().all(|p| p.cmpge(BEAM.0).all() && p.cmple(BEAM.1).all());
        }
        let Some(Bumper(.., bands)) = self.bumper(part) else { return false };
        let (low, high) = bands.iter().fold((f32::MAX, f32::MIN), |(low, high), b| (low.min(b.0.0), high.max(b.0.1)));
        let end = -part.place().1.signum();
        if f.at.iter().any(|p| p.y < low - 2e-3 || p.y > high + 2e-3 || p.z * end < 0.0) {
            return false;
        }
        if self == Self::Of(CarKind::Pickup) && is_paint(f.colors[0]) {
            return false;
        }
        f.at.iter().all(|p| strips.has(*p))
    }

    /// The door, as if it were on the right, up to a little under the windows: whoever looks out over it has a mirror there.
    /// Where the doors are far from the middle of a side it is a panel in the middle.
    fn door(self) -> Option<Door> {
        let panel = |z, y, inner| Door { way: Way::Hinged, z, y, inner, mirror: f32::MAX, grip: (0.0, 0.0), arch: None };
        Some(match self {
            Self::Of(CarKind::Bogetta) => panel((-0.30, 0.42), (0.26, 0.60), 0.285),
            Self::Of(CarKind::IceCream) => panel((-0.55, 0.55), (0.36, 0.98), 0.88),
            Self::Of(CarKind::Bus) => panel((-0.70, 0.70), (0.47, 1.36), 1.05),
            Self::Of(CarKind::Truck) => panel((-0.66, 0.66), (1.19, 1.68), 1.14),
            _ => {
                let cabin = match self {
                    Self::Lowrider => Cabin { make: Make::Lowrider(0), ..CarKind::Sedan.into() },
                    Self::Of(kind) => kind.into(),
                    _ => return None,
                };
                let it = doors::door(cabin)?;
                Door { way: Way::Hinged, y: (it.y.0, it.y.1 - 0.07), mirror: f32::MAX, ..it }
            }
        })
    }

    /// Half its width and half its length, without what stands out.
    fn half(self) -> (f32, f32) {
        match self {
            Self::Of(CarKind::Truck) => (1.25, 7.5),
            Self::Of(CarKind::Bogetta) => (0.37, 1.6),
            _ => self.bumper(Part::Tail).map_or((0.9, 2.2), |b| b.0.half),
        }
    }

    /// Where a loose part belongs, how it hangs, and how it lies on the road for whoever puts it back.
    pub fn places(self, part: Part) -> Option<[Transform; 3]> {
        match self {
            Self::Of(CarKind::Albatross) => return albatross::places(part),
            Self::Of(CarKind::GolfCart) => return cart::places(part),
            Self::LargeCart => return Some(cart::places(part)?.map(|t| Transform { translation: t.translation * LARGER, ..t })),
            Self::Of(CarKind::Bogetta) if part.place().0 == 0.0 => return bogetta::places(part),
            _ => {}
        }
        let turned = |at: Vec3, about: Vec3, turn: Quat| Transform::from_translation(about + turn * (at - about)).with_rotation(turn);
        let (w, l) = self.half();
        Some(match part {
            Part::Nose | Part::Tail => {
                let end = -part.place().1.signum();
                let (low, high) = match self.bumper(part) {
                    Some(it) => it.3[0].0,
                    None if self == Self::Of(CarKind::Truck) => (BEAM.0.y, BEAM.1.y),
                    None => return None,
                };
                let at = v(0.0, (low + high) / 2.0, end * l);
                // It still hangs on one side, and the other is on the road.
                let tilt = ((low - 0.04) / (w * 1.9)).asin();
                let turn = Quat::from_rotation_y(-0.08) * Quat::from_rotation_z(-end * tilt);
                let mut hangs = turned(at, at.with_x(end * -w * 0.95), turn);
                hangs.translation.z += end * 0.09;
                let lies = Transform::from_xyz(0.0, (high - low) / 2.0 + 0.01, end * (l + 0.26)).with_rotation(Quat::from_rotation_y(0.09));
                [Transform::from_translation(at), hangs, lies]
            }
            Part::Left | Part::Right => {
                let (it, side) = (self.door()?, part.place().0);
                let at = v(side * w, (it.y.0 + it.y.1) / 2.0, (it.z.0 + it.z.1) / 2.0);
                let turn = Quat::from_rotation_y(side * 0.36) * Quat::from_rotation_x(0.07);
                let mut hangs = turned(at, v(side * w, it.y.1, it.z.0), turn);
                hangs.translation.x += side * 0.015;
                let lies = Transform::from_translation(at + v(side * 0.16, 0.05 - it.y.0, 0.0)).with_rotation(Quat::from_rotation_z(side * 0.20));
                [Transform::from_translation(at), hangs, lies]
            }
            _ => return None,
        })
    }

    /// Takes such a part off the car, and leaves what is behind it in `bare`. The part is as `places` has it.
    pub fn take_off(self, m: &mut Shape, part: Part, bare: Rgb) -> Shape {
        match self {
            Self::Of(CarKind::Albatross) => return albatross::take_off(m, part, bare),
            Self::Of(CarKind::GolfCart) => return cart::take_off(m, part, bare),
            Self::LargeCart => {
                let sized = |m: &Shape, size: f32| {
                    let mut it = Shape::new();
                    it.add(m, Transform::from_scale(Vec3::splat(size)));
                    it
                };
                let mut small = sized(m, 1.0 / LARGER);
                let loose = cart::take_off(&mut small, part, bare);
                *m = sized(&small, LARGER);
                return sized(&loose, LARGER);
            }
            Self::Of(CarKind::Bogetta) if part.place().0 == 0.0 => return bogetta::take_off(m, part, bare),
            _ => {}
        }
        let Some([home, ..]) = self.places(part) else { return Shape::new() };
        let mut loose = Shape::new();
        if part.place().0 != 0.0 {
            let Some(door) = self.door() else { return loose };
            loose = doors::tear(m, &door, part.place().0, bare);
        } else {
            let strips = self.strips(part);
            for f in m.take(|f| self.is_own(part, &strips, f)) {
                loose.put(&f);
                // Its other side.
                let in_a_little = f.way() * -0.008;
                let [a, b, c] = f.at.map(|p| p + in_a_little);
                loose.lit().tri(a, c, b, DARK);
            }
            // The large front of the truck bends further than that.
            let out = if self == Self::Of(CarKind::Truck) { 0.025 } else { 0.012 };
            m.add(&self.strips_out(part, Some(out), bare), Transform::IDENTITY);
            // A plate that was let into it is still held by something.
            if let (Self::Of(kind), Part::Tail, Some(Bumper(hull, .., bands))) = (self, part, self.bumper(part)) {
                let at = plate::place(kind);
                let (low, high) = bands[0].0;
                if at.y > low && at.y < high + 0.05 {
                    let (from, to) = (hull.half.1 - 0.04, at.z - 0.018);
                    m.lit().cube(v(0.0, at.y, (from + to) / 2.0), v(0.44, 0.09, to - from), DARK);
                }
            }
        }
        let mut it = Shape::new();
        it.add(&loose, Transform::from_translation(-home.translation));
        it
    }

    /// Where the sides get their dents, if that is not in the middle.
    pub fn flank(self, part: Part) -> Option<Vec3> {
        let side = part.place().0;
        if side == 0.0 || part.is_tire() {
            return None;
        }
        if self.is_cart() {
            return Some(cart::flank(part) * self.scale());
        }
        let at = self.places(part)?[0].translation;
        (self != Self::Of(CarKind::Albatross)).then_some(at)
    }
}

/// The faces of a bumper, and which of them are how far across. Cars break while somebody drives, so this has to be quick.
struct Strips {
    /// How much differences along each axis count.
    flat: Vec3,
    all: Vec<([Vec3; 3], Vec3, Vec3)>,
    across: Vec<Vec<usize>>,
}

impl Strips {
    /// What is closer than this is on it.
    const APART: f32 = 0.003;

    fn column(x: f32) -> usize {
        ((x + 1.4) * 10.0).clamp(0.0, 27.0) as usize
    }

    fn has(&self, p: Vec3) -> bool {
        let p = p * self.flat;
        self.across[Self::column(p.x)].iter().map(|i| &self.all[*i]).any(|(at, low, high)| p.cmpge(*low).all() && p.cmple(*high).all() && beside(p, *at) < Self::APART)
    }
}

/// Whether one of these faces is the same as another one, but for how `same` takes their corners.
pub fn among(own: Vec<Facet>, slack: f32, same: impl Fn(Vec3, Vec3) -> bool) -> impl Fn(&Facet) -> bool {
    let (low, high) = own.iter().flat_map(|f| f.at).fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
    let (low, high) = (low - slack, high + slack);
    move |f| f.at.iter().all(|p| p.cmpge(low).all() && p.cmple(high).all()) && own.iter().any(|g| (0..3).all(|k| same(g.at[k], f.at[k])))
}

/// How far a point is from a triangle.
fn beside(p: Vec3, [a, b, c]: [Vec3; 3]) -> f32 {
    let normal = (b - a).cross(c - a);
    let edges = [(a, b), (b, c), (c, a)];
    if normal.length_squared() > 1e-12 && edges.iter().all(|(a, b)| (*b - *a).cross(p - *a).dot(normal) >= 0.0) {
        return (p - a).dot(normal.normalize()).abs();
    }
    let along = |(a, b): (Vec3, Vec3)| {
        let way = b - a;
        p.distance(a + way * ((p - a).dot(way) / way.length_squared().max(1e-12)).clamp(0.0, 1.0))
    };
    edges.into_iter().map(along).fold(f32::MAX, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{garage, shop::Wear, trim};
    use protocol::Tune;
    use sim::studio::PROP;

    /// They are found by where they are. If somebody moves one, nothing would come off, and nobody would be told.
    #[test]
    fn cars_have_what_they_lose() {
        let lifted = Wear::default().tuned(Tune { height: Tune::LIFTED, ..Tune::default() });
        let mut all: Vec<(Sort, Sort, Shape)> = Vec::new();
        for kind in CarKind::EVERY.into_iter().filter(|k| !k.is_bike()) {
            for wear in [Wear::default(), lifted] {
                let car = trim::loaded(kind, garage::paint(kind), wear);
                all.push((Sort::Of(kind), Sort::of(Kind::Own(kind), &car), car));
            }
        }
        for color in (0..6).chain([PROP, PROP + 2, PROP + 4]) {
            let car = rides::shape(Kind::Car, color);
            all.push((Cabin::of(Kind::Car, color, None).into(), Sort::of(Kind::Car, &car), car));
        }
        for style in 0..3 {
            let car = crew::taken(style);
            all.push((Sort::Lowrider, Sort::of(Kind::Car, &car), car));
        }
        for (want, sort, mut car) in all {
            assert_eq!(want, sort);
            for part in Part::PANELS {
                let count = sort.take_off(&mut car, part, 0).faces().count();
                assert!(count >= 12, "{sort:?} has no {part:?} to lose");
            }
        }
    }
}
