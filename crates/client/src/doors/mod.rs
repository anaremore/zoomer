//! Car doors that open. A door is cut out of the finished shape of a car, so paint, dents, stripes and
//! letters stay on it, and it only exists while it moves: a closed car is drawn as if there were none.
//! `swing` says when that is, `entry` how people get through it.

pub mod entry;
pub mod rehearsal;
pub mod swing;

use bevy::prelude::*;
use sim::CarKind;

use crate::{
    art::{Facet, Rgb, Shape},
    bodywork::SEAL,
    cabins::{Cabin, Make},
    scene::CHROME,
};

const LINING: Rgb = 0x3B3156;
const LEATHER: Rgb = 0xC98B5A;
const FLOOR: Rgb = 0x2B2440;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// Around its front edge.
    Hinged,
    /// Out a little and then back along the car.
    Sliding,
    /// In two halves, like that of a bus.
    Folding,
    /// Up, for show.
    Scissor,
}

/// The door of one kind of car, as if it were on the right. The one on the left is the same.
#[derive(Clone, Copy, Debug)]
pub struct Door {
    pub way: Way,
    /// Its front and back edge.
    pub z: (f32, f32),
    /// Its lower edge, and just over the bottom of the windows.
    pub y: (f32, f32),
    /// Half the width of the room inside.
    pub inner: f32,
    /// What is over the bottom of the windows and further out than this is a mirror on the door.
    pub mirror: f32,
    /// Its handle.
    pub grip: (f32, f32),
    /// How far out the dark box around a wheel under it goes, and how high.
    pub arch: Option<(f32, f32)>,
}

/// None for those that people climb into over the side. The numbers are those of the seams in each car's body.
pub fn door(cabin: impl Into<Cabin>) -> Option<Door> {
    let Cabin { kind, make, .. } = cabin.into();
    let hinged = |z, y, inner, mirror, grip| Door { way: Way::Hinged, z, y, inner, mirror, grip, arch: None };
    Some(match kind {
        _ if matches!(make, Make::Lowrider(_)) => hinged((-0.62, 0.62), (0.232, 0.81), 0.74, 0.81, (0.42, 0.72)),
        CarKind::Coupe => hinged((-0.52, 0.66), (0.2785, 0.83), 0.80, 0.855, (0.5, 0.67)),
        CarKind::Muscle => hinged((-0.36, 0.92), (0.30, 0.86), 0.84, 0.90, (0.74, 0.72)),
        CarKind::Police => hinged((-0.72, 0.18), (0.29, 0.92), 0.84, 0.90, (0.04, 0.77)),
        CarKind::Pickup => hinged((-0.94, 0.74), (0.50, 1.16), 0.87, 0.95, (0.58, 1.0)),
        CarKind::Taxi | CarKind::Sedan => hinged((-0.72, 0.34), (0.275, 0.915), 0.74, 0.825, (0.18, 0.78)),
        CarKind::Woodie => hinged((-0.62, 0.22), (0.34, 1.075), 0.76, 0.855, (0.08, 0.9)),
        CarKind::Dogleg => Door { way: Way::Scissor, ..hinged((-0.55, 0.62), (0.215, 0.875), 0.80, 0.85, (0.44, 0.73)) },
        CarKind::ShotCaller => hinged((-0.58, 0.72), (0.23, 0.885), 0.80, 0.90, (0.52, 0.73)),
        CarKind::Truck => {
            let ahead = kind.spec().half_length - 1.2;
            let z = (-0.72 - ahead, 0.52 - ahead);
            Door { arch: Some((1.09, 1.13)), ..hinged(z, (0.86, 1.80), 0.995, 1.17, (0.36 - ahead, 1.5)) }
        }
        CarKind::Van => Door { way: Way::Sliding, ..hinged((-1.0, 0.2), (0.33, 1.22), 0.82, 0.95, (-0.86, 1.0)) },
        CarKind::IceCream => Door { way: Way::Sliding, arch: Some((0.93, 0.83)), ..hinged((-2.1, -1.12), (0.34, 1.14), 0.88, 0.96, (-2.0, 0.92)) },
        CarKind::Bus => Door { way: Way::Folding, ..hinged((-4.45, -3.80), (0.47, 1.50), 1.05, 1.30, (-3.88, 1.1)) },
        CarKind::GolfCart | CarKind::Bogetta | CarKind::Albatross => return None,
        CarKind::Scooter | CarKind::Cruiser | CarKind::Rocket | CarKind::DirtBike => return None,
    })
}

/// How far hinged ones open, in radians.
const WIDE: f32 = 1.12;

impl Door {
    /// Where its halves are, or the one piece it is, `share` of the way open. `side` is -1 for the left.
    /// `x` is how far out its hinges are.
    pub fn leaves(&self, side: f32, x: f32, share: f32) -> [Transform; 2] {
        let turn = |angle: f32| Quat::from_rotation_y(side * angle);
        let hinge = Vec3::new(side * x, 0.0, self.z.0);
        let long = self.z.1 - self.z.0;
        match self.way {
            Way::Hinged => [Transform::from_translation(hinge).with_rotation(turn(WIDE * share)); 2],
            Way::Sliding => {
                let out = (share * 6.0).clamp(0.0, 1.0);
                let back = ((share - 0.1) / 0.9).max(0.0) * long * 0.98;
                [Transform::from_translation(hinge + Vec3::new(side * 0.14 * out, 0.0, back)); 2]
            }
            Way::Folding => {
                let first = Transform::from_translation(hinge).with_rotation(turn(1.45 * share));
                let second = first * Transform::from_xyz(0.0, 0.0, long / 2.0).with_rotation(turn(-2.8 * share));
                [first, second]
            }
            Way::Scissor => {
                let up = Quat::from_rotation_z(-side * 0.16 * share) * Quat::from_rotation_x(-1.2 * share);
                let high = Vec3::Y * self.y.1;
                [Transform::from_translation(hinge + high) * Transform::from_rotation(up) * Transform::from_translation(-high); 2]
            }
        }
    }

    /// The handle, in the car's own space.
    pub fn handle(&self, side: f32, x: f32, share: f32) -> Vec3 {
        let leaves = self.leaves(side, x, share);
        let (which, from) = if self.way == Way::Folding { (1, (self.z.0 + self.z.1) / 2.0) } else { (0, self.z.0) };
        leaves[which].transform_point(Vec3::new(side * 0.04, self.grip.1, self.grip.0 - from))
    }

    /// Its back edge, where one pushes it shut.
    pub fn edge(&self, side: f32, x: f32, share: f32) -> Vec3 {
        match self.way {
            Way::Hinged => self.leaves(side, x, share)[0].transform_point(Vec3::new(side * 0.02, self.y.1 - 0.1, self.z.1 - self.z.0 - 0.06)),
            _ => self.handle(side, x, share),
        }
    }
}

/// What is left of a car, its door, and the frame that one is in.
pub struct Cut {
    pub rest: Shape,
    /// One, or two for a folding door. Each starts at its own hinge.
    pub leaves: Vec<Shape>,
    /// How far out the hinges are.
    pub hinge: f32,
    pub frame: Shape,
}

/// Parts the inner sides of the doors of a cabin where the doors end: what stays in the car, and what goes along with the
/// left and the right one.
pub fn cards(cabin: Cabin, all: &Shape) -> (Shape, [Shape; 2]) {
    let Some(it) = door(cabin) else { return (all.clone(), default()) };
    let (mut stays, mut cards) = (Shape::new(), [Shape::new(), Shape::new()]);
    stays.indoors();
    // Doors are measured in the car.
    let (there, back) = (cabin.frame(), Transform::from_matrix(cabin.frame().to_matrix().inverse()));
    let mut whole = Shape::new();
    whole.add(all, there);
    let mut left: Vec<Facet> = whole.take(|_| true);
    for (side, card) in [-1.0, 1.0].into_iter().zip(&mut cards) {
        let mut mine: Vec<Facet> = Vec::new();
        let mut rest = Vec::new();
        left.iter().for_each(|f| f.cut(Vec3::X * side, 0.0, &mut mine, &mut rest));
        for (normal, far) in [(Vec3::Y, it.y.0), (Vec3::Z, it.z.0), (Vec3::NEG_Z, -it.z.1)] {
            let mut within = Vec::new();
            mine.iter().for_each(|f| f.cut(normal, far, &mut within, &mut rest));
            mine = within;
        }
        left = rest;
        card.indoors();
        for f in &mine {
            card.put(f);
            // Both are closed where they part.
            for k in 0..3 {
                let (a, b) = (f.at[k], f.at[(k + 1) % 3]);
                let on = |z: f32| (a.z - z).abs() < 2e-4 && (b.z - z).abs() < 2e-4;
                if on(it.z.0) || on(it.z.1) {
                    // Not in one plane with the frame of the door, and with what ends there anyway.
                    let into = Vec3::Z * if on(it.z.0) { 0.002 } else { -0.002 };
                    let deep = |p: Vec3| p.with_x(side * it.inner.max(p.x * side));
                    card.quad(b + into, a + into, deep(a) + into, deep(b) + into, SEAL);
                    stays.quad(a - into, b - into, deep(b) - into, deep(a) - into, FLOOR);
                }
            }
        }
    }
    left.iter().for_each(|f| stays.put(f));
    let home = |m: Shape| {
        let mut it = Shape::new();
        it.add(&m, back);
        it
    };
    (home(stays), cards.map(home))
}

/// Cuts the door on one side out of a car. `card` is its inner side, in the car's own space.
pub fn cut(whole: &Shape, it: &Door, side: f32, card: &Shape) -> Cut {
    cut_out(whole, it, side, card, false)
}

/// The same, and `closed` if its upper edge can be seen too, because it isn't under a window.
fn cut_out(whole: &Shape, it: &Door, side: f32, card: &Shape, closed: bool) -> Cut {
    let mut rest = whole.clone();
    let (low, high) = (Vec3::new(it.inner - 0.004, it.y.0, it.z.0), Vec3::new(9.0, it.y.1, it.z.1));
    let out = Vec3::new(side, 1.0, 1.0);
    // Only what is near it has to be looked at more closely.
    let near = rest.take(|f| {
        let at = f.at.map(|p| p * out);
        let (from, to) = (at[0].min(at[1]).min(at[2]), at[0].max(at[1]).max(at[2]));
        to.cmpgt(low).all() && from.cmplt(high + Vec3::Y * 0.6).all()
    });
    let mut taken: Vec<Facet> = Vec::new();
    let planes = [
        (Vec3::X * side, low.x),
        (Vec3::Y, low.y),
        (Vec3::NEG_Y, -high.y),
        (Vec3::Z, low.z),
        (Vec3::NEG_Z, -high.z),
    ];
    for facet in near {
        let middle = (facet.at[0] + facet.at[1] + facet.at[2]) / 3.0 * out;
        let mirror = facet.at.iter().all(|p| p.y > high.y - 0.02 && p.x * side > it.mirror) && middle.z > low.z && middle.z < high.z;
        if mirror {
            taken.push(facet);
            continue;
        }
        let mut left = vec![facet];
        let mut stays = Vec::new();
        for (normal, far) in planes {
            let mut within = Vec::new();
            left.iter().for_each(|f| f.cut(normal, far, &mut within, &mut stays));
            left = within;
        }
        for f in left {
            let middle = (f.at[0] + f.at[1] + f.at[2]) / 3.0;
            let wheel = it.arch.is_some_and(|(x, y)| middle.x * side < x && middle.y < y);
            if wheel { stays.push(f) } else { taken.push(f) }
        }
        stays.iter().for_each(|f| rest.put(f));
    }
    let hinge = taken.iter().flat_map(|f| f.at).filter(|p| p.z < it.z.0 + 0.1 && p.y < it.y.1).fold(it.inner, |x, p| x.max(p.x * side)) - 0.012;
    let mut frame = Shape::new();
    frame.indoors();
    rims(&mut frame, &taken, it, side, it.z, (true, closed));
    let middle = (it.z.0 + it.z.1) / 2.0;
    let halves = if it.way == Way::Folding { vec![(it.z.0, middle), (middle, it.z.1)] } else { vec![it.z] };
    let leaves = halves.into_iter().map(|z| {
        let mut facets = Vec::new();
        for f in &taken {
            let (mut behind, mut within) = (Vec::new(), Vec::new());
            f.cut(Vec3::Z, z.0, &mut within, &mut behind);
            if z.0 == it.z.0 {
                within.append(&mut behind);
            }
            for f in within {
                if z.1 == it.z.1 { facets.push(f) } else { f.cut(Vec3::NEG_Z, -z.1, &mut facets, &mut Vec::new()) }
            }
        }
        let mut leaf = Shape::new();
        facets.iter().for_each(|f| leaf.put(f));
        leaf.indoors();
        rims(&mut leaf, &facets, it, side, z, (false, closed));
        lining(&mut leaf, &facets, it, side, z, card.is_empty());
        // What slides along the car has less room for an armrest.
        let flat = if it.way == Way::Sliding { 0.3 } else { 1.0 };
        for f in card.faces() {
            let (mut within, mut inside) = (Vec::new(), Vec::new());
            f.cut(Vec3::Z, z.0 - 1e-4, &mut within, &mut Vec::new());
            within.iter().for_each(|f| f.cut(Vec3::NEG_Z, -z.1 - 1e-4, &mut inside, &mut Vec::new()));
            for mut f in inside {
                f.at = f.at.map(|p| p.with_x(side * (it.inner - 0.002 - (it.inner - 0.002 - p.x * side).max(0.0) * flat)));
                leaf.put(&f);
            }
        }
        let mut local = Shape::new();
        // The second half hangs on the first one.
        local.add(&leaf, Transform::from_xyz(-side * hinge, 0.0, -z.0));
        local
    });
    Cut { leaves: leaves.collect(), rest, hinge, frame }
}

/// Tears a door off one side of a car, one that ends under the windows, and closes the car behind it with a wall of `bare`: it
/// is not made to be looked into there. The door is in the car's own space.
pub fn tear(whole: &mut Shape, it: &Door, side: f32, bare: Rgb) -> Shape {
    let made = cut_out(whole, it, side, &Shape::new(), true);
    *whole = made.rest;
    whole.add(&made.frame, Transform::IDENTITY);
    let v = |y: f32, z: f32| Vec3::new(side * it.inner, y, z);
    let (a, b, c, d) = (v(it.y.0, it.z.1), v(it.y.0, it.z.0), v(it.y.1, it.z.0), v(it.y.1, it.z.1));
    if side > 0.0 { whole.lit().quad(a, b, c, d, bare) } else { whole.lit().quad(b, a, d, c, bare) };
    let mut door = Shape::new();
    for leaf in &made.leaves {
        door.add(leaf, Transform::from_xyz(side * made.hinge, 0.0, it.z.0));
    }
    door
}

/// Follows the edge of the cut inwards. That is how thick the door is, or for the car the frame it falls into.
fn rims(m: &mut Shape, skin: &[Facet], it: &Door, side: f32, z: (f32, f32), (frame, closed): (bool, bool)) {
    let deep = |p: Vec3| Vec3::new(side * it.inner.min(p.x * side), p.y, p.z);
    for f in skin {
        // Not of handles and letters, which stand on the metal.
        if f.way().x * side < 0.2 {
            continue;
        }
        for k in 0..3 {
            let (a, b) = (f.at[k], f.at[(k + 1) % 3]);
            let on = |p: Vec3| [(p.z - z.0).abs() < 2e-4, (p.z - z.1).abs() < 2e-4, (p.y - it.y.0).abs() < 2e-4, closed && (p.y - it.y.1).abs() < 2e-4];
            if !on(a).iter().zip(on(b)).any(|(a, b)| *a && b) {
                continue;
            }
            if frame { m.quad(a, b, deep(b), deep(a), FLOOR) } else { m.quad(b, a, deep(a), deep(b), SEAL) };
        }
    }
}

/// The side of a door that its driver sees.
fn lining(m: &mut Shape, skin: &[Facet], it: &Door, side: f32, z: (f32, f32), bare: bool) {
    const STEPS: usize = 6;
    let x = side * it.inner;
    let long = z.1 - z.0;
    // Up to the metal, which is not equally high everywhere, and down to a wheel under it.
    let at = |k: usize| z.0 + long * k as f32 / STEPS as f32;
    let near = |k: usize| skin.iter().flat_map(|f| f.at).filter(move |p| (p.z - at(k)).abs() < long * 0.18 && p.y <= it.y.1);
    let ends: Vec<(f32, f32)> = (0..=STEPS)
        .map(|k| near(k).fold((it.y.1, it.y.0), |(low, high), p| (low.min(p.y), high.max(p.y))))
        .map(|(low, high)| (low.max(it.y.0), high - 0.012))
        .collect();
    let mut wall = |from: f32, to: f32, x: f32, color: Rgb| {
        for k in 0..STEPS {
            let p = |k: usize, t: f32| Vec3::new(x, ends[k].0 + (ends[k].1 - ends[k].0) * t, at(k));
            let (a, b, c, d) = (p(k, from), p(k + 1, from), p(k + 1, to), p(k, to));
            if side > 0.0 { m.quad(a, b, c, d, color) } else { m.quad(b, a, d, c, color) };
        }
    };
    wall(0.0, 1.0, x, LINING);
    if !bare {
        return;
    }
    wall(0.38, 0.66, x - side * 0.012, LEATHER);
    let (low, high) = ends[STEPS * 2 / 3];
    let pull = Vec3::new(x - side * 0.035, low + (high - low) * 0.72, z.0 + long * 0.66);
    m.cube(pull, Vec3::new(0.03, 0.03, (long * 0.2).min(0.2)), CHROME);
}

/// The room behind an open door, down to the floor. `floor` is where feet stand, and `over` how high the
/// ordinary inside of the car begins.
fn footwell(m: &mut Shape, it: &Door, side: f32, floor: f32, over: f32) {
    let v = |x: f32, y: f32, z: f32| Vec3::new(side * x, y, z);
    let (x, z) = (it.inner, it.z);
    let mut quad = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Rgb| {
        if side > 0.0 { m.quad(a, b, c, d, color) } else { m.quad(b, a, d, c, color) };
    };
    // A mat on the floor that is there anyway, not in one plane with it.
    let floor = floor.max(it.y.0) + 0.028;
    // The step up to the floor, the floor, what is between the seats, and both ends.
    quad(v(x, it.y.0, z.1), v(x, it.y.0, z.0), v(x, floor, z.0), v(x, floor, z.1), FLOOR);
    quad(v(0.03, floor, z.1), v(x, floor, z.1), v(x, floor, z.0), v(0.03, floor, z.0), FLOOR);
    let over = over.max(floor + 0.05);
    quad(v(0.03, floor, z.1), v(0.03, floor, z.0), v(0.03, over, z.0), v(0.03, over, z.1), LINING);
    quad(v(0.03, floor, z.0), v(x, floor, z.0), v(x, over, z.0), v(0.03, over, z.0), LINING);
    quad(v(x, floor, z.1), v(0.03, floor, z.1), v(0.03, over, z.1), v(x, over, z.1), LINING);
}

// ---------------------------------------------------------------- Hoods

/// A hood that opens, cut from the finished car like a door. For whoever repairs one.
pub struct Hood {
    /// The car without it.
    pub rest: Shape,
    /// Starts at its hinge.
    pub lid: Shape,
    /// What is under it: a dark room with an engine in it. In the car's own space.
    pub bay: Shape,
    pub hinge: Vec3,
    /// Its front edge, where one lifts it, measured from the hinge.
    pub lip: Vec3,
}

impl Hood {
    pub fn place(&self, share: f32) -> Transform {
        Transform::from_translation(self.hinge).with_rotation(Quat::from_rotation_x(0.95 * share))
    }
}

/// Its front and back edge, half its width, and what is all below it. None for those whose engine is elsewhere.
pub fn bonnet(kind: CarKind) -> Option<((f32, f32), f32, f32)> {
    Some(match kind {
        CarKind::Coupe => ((-1.95, -0.74), 0.66, 0.64),
        CarKind::Muscle => ((-2.10, -0.48), 0.68, 0.66),
        CarKind::Police => ((-2.10, -0.92), 0.68, 0.70),
        CarKind::Pickup => ((-2.30, -1.14), 0.70, 0.98),
        CarKind::Taxi | CarKind::Sedan => ((-1.95, -1.02), 0.64, 0.68),
        CarKind::Woodie => ((-2.20, -0.98), 0.66, 0.82),
        CarKind::ShotCaller => ((-2.40, -0.76), 0.66, 0.68),
        // As wide as what is dark on it.
        CarKind::Dogleg => ((-2.08, -0.74), 0.525, 0.60),
        // From seam to seam, on the flat of its back.
        CarKind::Albatross => (crate::legends::albatross::BONNET, 0.38, 0.58),
        // Its round nose, between the badge and the windshield.
        CarKind::Bogetta => ((-1.30, -0.50), 0.19, 0.46),
        _ => return None,
    })
}

/// The same for a boot.
fn boot_of(kind: CarKind) -> Option<((f32, f32), f32, f32)> {
    (kind == CarKind::ShotCaller).then_some(((1.84, 2.60), 0.70, 0.70))
}

pub fn has_boot(kind: CarKind) -> bool {
    boot_of(kind).is_some()
}

/// Cuts the hood off a car. It leaves dents, paint and stripes on it.
pub fn hood(whole: &Shape, kind: CarKind) -> Option<Hood> {
    Some(lift_off(whole, bonnet(kind)?, None))
}

/// The same with the lid of its boot, and with what they keep in there.
pub fn boot(whole: &Shape, kind: CarKind) -> Option<Hood> {
    Some(lift_off(whole, boot_of(kind)?, Some(crate::legends::caller::load)))
}

/// Where the lid of a boot is that is open this far.
pub fn boot_lid(hinge: Vec3, share: f32) -> Transform {
    Transform::from_translation(hinge).with_rotation(Quat::from_rotation_x(-1.05 * share))
}

/// `load` draws what is in a boot, from its floor, half its width and where it begins and ends. A hood has an
/// engine under it, and its hinge at the back.
fn lift_off(whole: &Shape, ((front, back), wide, low): ((f32, f32), f32, f32), load: Option<fn(&mut Shape, f32, f32, (f32, f32))>) -> Hood {
    let mut rest = whole.clone();
    let near = rest.take(|f| f.at.iter().any(|p| p.y > low) && f.at.iter().any(|p| p.z < back) && f.at.iter().any(|p| p.z > front));
    // Surfboards on the roof reach over it, and stay where they are.
    let planes = [(Vec3::X, -wide), (Vec3::NEG_X, -wide), (Vec3::Y, low), (Vec3::NEG_Y, -low - if load.is_some() { 0.8 } else { 0.45 }), (Vec3::Z, front), (Vec3::NEG_Z, -back)];
    let mut skin: Vec<Facet> = Vec::new();
    for facet in near {
        let mut left = vec![facet];
        for (normal, far) in planes {
            let mut within = Vec::new();
            left.iter().for_each(|f| f.cut(normal, far, &mut within, &mut Vec::new()));
            left = within;
        }
        if left.is_empty() {
            rest.put(&facet);
            continue;
        }
        let mut left = vec![facet];
        for (normal, far) in planes {
            let (mut within, mut stays) = (Vec::new(), Vec::new());
            left.iter().for_each(|f| f.cut(normal, far, &mut within, &mut stays));
            stays.iter().for_each(|f| rest.put(f));
            left = within;
        }
        skin.append(&mut left);
    }
    // Arches and whatever else is well under the metal of a hood stay in the car.
    if load.is_none() {
        let top: Vec<Facet> = skin.iter().filter(|f| f.way().y > 0.4).cloned().collect();
        skin.retain(|f| {
            let under = top.iter().any(|t| t.over(f.at.iter().sum::<Vec3>() / 3.0).is_some_and(|gap| gap > 0.06));
            if under {
                rest.put(f);
            }
            !under
        });
    }
    let level = |z: f32| skin.iter().flat_map(|f| f.at).filter(|p| (p.z - z).abs() < 0.02 && p.x.abs() > wide * 0.5).fold(low + 0.02, |y, p| y.max(p.y));
    let ends = [back, front].map(|z| Vec3::new(0.0, level(z), z));
    let [hinge, lip] = if load.is_some() { [ends[1], ends[0]] } else { ends };
    let mut m = Shape::new();
    skin.iter().for_each(|f| m.put(f));
    m.indoors();
    // Its lower side, a little under the metal.
    for f in skin.iter().filter(|f| f.way().y > 0.4) {
        let [a, b, c] = f.at.map(|p| p - Vec3::Y * 0.022);
        m.tri(a, c, b, LINING);
    }
    let mut lid = Shape::new();
    lid.add(&m, Transform::from_translation(-hinge));
    let mut bay = Shape::new();
    bay.indoors();
    let (x, floor, v) = (wide, low - 0.22, Vec3::new);
    let edge = |z: f32| ends[usize::from(z == front)].y - 0.03;
    bay.quad(v(-x, floor, back), v(x, floor, back), v(x, floor, front), v(-x, floor, front), FLOOR);
    bay.quad(v(-x, floor, front), v(x, floor, front), v(x, edge(front), front), v(-x, edge(front), front), LINING);
    bay.quad(v(x, floor, back), v(-x, floor, back), v(-x, edge(back), back), v(x, edge(back), back), LINING);
    for s in [-1.0, 1.0] {
        let (a, b, c, d) = (v(s * x, floor, back), v(s * x, floor, front), v(s * x, edge(front), front), v(s * x, edge(back), back));
        if s < 0.0 { bay.quad(a, b, c, d, LINING) } else { bay.quad(b, a, d, c, LINING) };
    }
    if let Some(load) = load {
        load(&mut bay, floor, x, (front, back));
        return Hood { rest, lid, bay, hinge, lip: lip - hinge };
    }
    // The engine, and what else one points at with a serious face.
    let (middle, long) = ((front + back) / 2.0, back - front);
    // Smaller where there is less room.
    let w = (x / 0.5).min(1.0);
    bay.lit();
    bay.cube(v(0.0, floor + 0.08, middle), v(0.46 * w, 0.15, long * 0.55), SEAL);
    bay.cube(v(0.0, floor + 0.175, middle), v(0.22 * w, 0.036, long * 0.46), CHROME);
    bay.cube(v(-x * 0.72, floor + 0.075, middle + long * 0.2), v(0.2 * w, 0.14, 0.26), LEATHER);
    bay.cube(v(x * 0.72, floor + 0.075, middle - long * 0.1), v(0.18 * w, 0.14, 0.34), CHROME);
    Hood { rest, lid, bay, hinge, lip: lip - hinge }
}
