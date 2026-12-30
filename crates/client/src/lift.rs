//! Lifted cars: the opposite of slammed ones, on larger tires, with what one sees under them then. Only for looks, like
//! the rest of `tuning`, and only for those in `protocol::Tune::lifts`.
//!
//! The frame belongs to the body and the axles to the wheels. The body leans on its springs and the wheels don't, so
//! what is between them follows both. All sizes are in the car's own space, where the road is `up` below zero.

use bevy::{camera::visibility::VisibilityRange, light::NotShadowCaster, prelude::*};
use sim::CarKind;
use std::{collections::HashMap, f32::consts::TAU};

use crate::{
    art::{Rgb, Shape},
    bodywork::{RUBBER, v},
    clips::Cast,
    emotes::cars::hop,
    garage,
    net::view::{self, Ghost, Remotes},
    scene::{Draw, Look, RoadWheel},
};

const FRAME: Rgb = 0x3B3452;
const STEEL: Rgb = 0x6E6787;
const LIGHT: Rgb = 0xA9A2B8;
/// Nobody sees what is under a car from further away.
const FAR: f32 = 45.0;

/// How one car is lifted.
#[derive(Debug)]
pub struct Raise {
    /// How much higher the body is.
    pub up: f32,
    /// Of the larger tires.
    pub radius: f32,
    pub width: f32,
    /// Half the distance between the wheels.
    pub apart: f32,
    /// The lowest part of the floor.
    floor: f32,
    /// How far the frame goes ahead of the front axle.
    nose: f32,
    /// How large everything below is, compared to the pickup.
    size: f32,
    /// How far from the middle the frame and the leaf springs are, and the dampers of the front axle. A wheel that is turned
    /// all the way needs the room beside them.
    rail: f32,
    damper: f32,
    /// How far right of the middle the gears of the front axle are.
    gears: f32,
    /// How far to each side the beam goes that joins both rails in front.
    beam: f32,
    /// How much further in the walls behind the front wheels are, so that those can still turn.
    pub well: f32,
    /// How much further from the wheels the lower ends of the arches are.
    pub arch: f32,
    /// Coils in front instead of leaves.
    coils: bool,
}

const PICKUP: Raise = Raise { up: 0.20, radius: 0.56, width: 0.33, apart: 0.95, floor: 0.46, nose: 0.84, size: 1.0, rail: 0.46, damper: 0.50, gears: 0.20, beam: 0.80, well: 0.075, arch: 0.025, coils: true };
const CART: Raise = Raise { up: 0.18, radius: 0.33, width: 0.22, apart: 0.57, floor: 0.265, nose: 0.37, size: 0.6, rail: 0.24, damper: 0.18, gears: 0.0, beam: 0.34, well: 0.045, arch: 0.075, coils: false };

/// None for those that can't be.
pub fn of(kind: CarKind) -> Option<&'static Raise> {
    match kind {
        CarKind::Pickup => Some(&PICKUP),
        CarKind::GolfCart => Some(&CART),
        _ => None,
    }
}

/// Where the coils stand on their axle: how far from the middle.
const COIL: f32 = 0.56;
/// Half as long as a leaf spring is.
const LEAF: f32 = 0.60;

impl Raise {
    /// The wheels of the car, larger. Their tires keep their tread and grow more than the rims, or it would look like a toy.
    /// Only the sides are stretched: the tread stays in the same shares of the radius, by which `spun` knows it.
    pub fn wheels(&self, kind: CarKind, wheels: Vec<(Vec3, Shape)>) -> Vec<(Vec3, Shape)> {
        let axles = garage::axles(kind);
        wheels.into_iter().enumerate().map(|(i, (home, wheel))| {
            let (_, z, r, wide) = axles[i / 2];
            let (rim, new) = (r * 0.68, r * 0.70);
            let (side_ends, there) = (r * 0.88, self.radius * 0.88);
            let mut it = wheel.moved(|p| {
                let far = p.yz().length();
                let to = match far {
                    _ if far < rim => far / rim * new,
                    _ if far < side_ends => new + (far - rim) / (side_ends - rim) * (there - new),
                    _ => far / r * self.radius,
                };
                let k = if far > 1e-4 { to / far } else { 1.0 };
                v(p.x * self.width / wide, p.y * k, p.z * k)
            });
            // One sees them from behind too, where they were open.
            let side = home.x.signum();
            let back = |share: f32| v(-side * self.width * share, 0.0, 0.0);
            it.bar(back(0.47), back(0.42), new * 0.98, 20, RUBBER);
            it.bar(back(0.53), back(0.43), new * 0.55, 14, STEEL);
            (v(side * self.apart, self.radius, z), it)
        }).collect()
    }

    /// Half as wide as their treads, and how far out they are, for the marks that they leave.
    pub fn tread(&self) -> (f32, f32) {
        (self.width * 0.46, self.apart)
    }

    /// The middle of an axle while the car stands still.
    fn hub(&self, kind: CarKind, i: usize) -> Vec3 {
        v(0.0, self.radius - self.up, garage::axles(kind)[i].1)
    }

    /// What hangs below the floor.
    fn low(&self) -> f32 {
        self.floor - 0.09 * self.size
    }

    /// Where the shaft to this axle leaves the gearbox.
    fn output(&self, i: usize) -> Vec3 {
        if i == 0 { v(self.gears * 0.5, self.low(), -0.38 * self.size) } else { v(0.0, self.low(), 0.28 * self.size) }
    }

    /// The ends of a damper on the right: on the body, and on the axle as seen from its middle.
    fn damper(&self, hub: Vec3, i: usize) -> (Vec3, Vec3) {
        let k = self.size;
        match i {
            0 if self.coils => (v(self.damper, self.floor + 0.22 * k, hub.z + 0.15 * k), v(self.damper, 0.0, 0.10 * k)),
            // They lean towards the middle of the car.
            0 => (v(self.damper, self.floor + 0.02 * k, hub.z + 0.36 * k), v(self.damper, -0.02 * k, 0.05 * k)),
            _ => (v(0.60 * k, self.floor + 0.02 * k, hub.z - 0.36 * k), v(0.58 * k, -0.02 * k, -0.05 * k)),
        }
    }

    fn frame(&self, kind: CarKind) -> Shape {
        let mut m = Shape::new();
        let (k, x, top) = (self.size, self.rail, self.floor + 0.012);
        let low = self.floor - 0.115 * k;
        let [front, back] = [0, 1].map(|i| self.hub(kind, i).z);
        let clear = 0.52 * k;
        for side in [-1.0, 1.0] {
            // The rails end before the axles, with a slant up into the floor, and go on behind them. In front they are
            // higher, or they would hide the axle.
            let rails = [(front + clear, back - clear, 0.16, 0.16, 0.0), (front - self.nose, front - 0.44 * k, 0.0, 0.12, 0.055), (back + 0.44 * k, back + 0.76 * k, 0.12, 0.05, 0.0)];
            for (from, to, a, b, up) in rails {
                m.block_at(side * x, (low + up * k, top), (0.045 * k, from + a * k, to - b * k), (0.045 * k, from, to), FRAME);
            }
        }
        for z in [front + clear + 0.24 * k, back - clear - 0.24 * k] {
            m.cube(v(0.0, low + 0.05 * k, z), v(2.0 * x, 0.07 * k, 0.09 * k), FRAME);
        }
        // Behind the bumper, which is only a thin sheet, both rails meet.
        let z = front - self.nose;
        m.block((low + 0.055 * k, top + 0.10 * k), (self.beam, z - 0.06 * k, z + 0.06 * k), (self.beam + 0.06 * k, z - 0.08 * k, z + 0.08 * k), FRAME);
        // Gearbox, from which both shafts start.
        m.block((low - 0.03 * k, top), (0.13 * k, -0.36 * k, 0.26 * k), (0.18 * k, -0.42 * k, 0.32 * k), STEEL);
        for i in 0..2 {
            let hub = self.hub(kind, i);
            let (body, axle) = self.damper(hub, i);
            for side in [1.0, -1.0] {
                let out = v(side, 1.0, 1.0);
                let (from, to) = (body * out, (hub + axle) * out);
                m.bar(from, from.lerp(to, 0.62), 0.044 * k, 10, FRAME);
                if i == 0 && self.coils {
                    // The bracket of the arm that holds the axle where it is.
                    m.block_at(side * 0.40, (low, top), (0.08, hub.z + 0.88, hub.z + 1.00), (0.08, hub.z + 0.84, hub.z + 1.04), FRAME);
                    continue;
                }
                for way in [-1.0, 1.0] {
                    // What a leaf spring hangs from.
                    let eye = v(side * x, self.low(), hub.z + way * LEAF * k);
                    m.cube(eye + Vec3::Y * 0.035 * k, v(0.105, 0.13, 0.09) * k, FRAME);
                    m.bar(eye - Vec3::X * 0.065 * k, eye + Vec3::X * 0.065 * k, 0.030 * k, 8, LIGHT);
                }
            }
        }
        m
    }

    /// An axle and what moves with it, around its own middle.
    fn axle(&self, kind: CarKind, i: usize) -> Shape {
        let (mut m, k, hub) = (Shape::new(), self.size, self.hub(kind, i));
        let end = self.apart - self.width * 0.44;
        m.bar(v(-end, 0.0, 0.0), v(end, 0.0, 0.0), 0.048 * k, 10, STEEL);
        // The gears in it, with a lid.
        let (x, out) = if i == 0 { (self.gears, -1.0) } else { (0.0, 1.0) };
        m.sphere(v(x, 0.0, 0.0), v(0.16, 0.135, 0.15) * k, (8, 14), |_, _| STEEL);
        m.bar(v(x, 0.0, out * 0.10 * k), v(x, 0.0, out * 0.165 * k), 0.095 * k, 12, LIGHT);
        m.bar(self.output(i) - hub, v(x, 0.0, -out * 0.12 * k), 0.034 * k, 8, LIGHT);
        let (body, axle) = self.damper(hub, i);
        for side in [1.0, -1.0] {
            let out = v(side, 1.0, 1.0);
            let (from, to) = (axle * out, (body - hub) * out);
            m.bar(from, from.lerp(to, 0.62), 0.036 * k, 10, LIGHT);
            if i == 0 && self.coils {
                m.bar(v(side * COIL, 0.03, 0.0), v(side * COIL, 0.065, 0.0), 0.085, 12, FRAME);
                m.bar(v(side * 0.34, self.low() - hub.y, 0.95), v(side * 0.38, -0.02, 0.03), 0.030, 8, STEEL);
            } else {
                m.cube(v(side * self.rail, -0.055 * k, 0.0), v(0.11, 0.05, 0.17) * k, FRAME);
            }
        }
        if i == 0 {
            // It steers with this.
            m.bar(v(-end, -0.01 * k, 0.13 * k), v(end, -0.01 * k, 0.13 * k), 0.018 * k, 6, LIGHT);
            for side in [-1.0, 1.0] {
                m.cube(v(side * (end - 0.02 * k), -0.005 * k, 0.07 * k), v(0.04, 0.05, 0.16) * k, STEEL);
            }
        }
        m
    }

    /// Where a spring is held by the body, and where the axle holds its other end, as seen from the middle of that.
    fn spring(&self, kind: CarKind, i: usize, side: f32) -> (Vec3, Vec3) {
        let (k, z) = (self.size, self.hub(kind, i).z);
        if i == 0 && self.coils {
            (v(side * COIL, self.floor + 0.27, z), v(side * COIL, 0.06, 0.0))
        } else {
            (v(side * self.rail, self.low(), z), v(side * self.rail, -0.075 * k, 0.0))
        }
    }

    /// The parts, and where each is while the car stands still.
    fn parts(&self, kind: CarKind) -> Vec<(Part, Shape, Transform)> {
        let mut all = vec![(Part::Frame, self.frame(kind), Transform::IDENTITY)];
        for i in 0..2 {
            let hub = self.hub(kind, i);
            all.push((Part::Axle(i), self.axle(kind, i), Transform::from_translation(hub)));
            for side in [-1.0, 1.0] {
                let (body, axle) = self.spring(kind, i, side);
                let long = body.y - (hub + axle).y;
                let shape = if i == 0 && self.coils { coil(long) } else { leaves(self.size, long) };
                all.push((Part::Spring(i, side), shape, Transform::from_translation(body)));
            }
        }
        all
    }

    /// All of it in one, for cars that stand still.
    pub fn under(&self, kind: CarKind) -> Shape {
        let mut m = Shape::new();
        for (_, shape, place) in self.parts(kind) {
            m.add(&shape, place);
        }
        m
    }
}

/// A pack of leaves, bent down to the axle in its middle, which is `sag` below both of its ends.
fn leaves(k: f32, sag: f32) -> Shape {
    let mut m = Shape::new();
    let (wide, thick) = (0.0375 * k, 0.011 * k);
    for (reach, under, color) in [(1.0, 0.0, STEEL), (0.58, 2.2 * thick, FRAME)] {
        const STEPS: usize = 8;
        let rows: Vec<Vec<Vec3>> = (0..=STEPS).map(|i| {
            let t = (i as f32 / STEPS as f32 * 2.0 - 1.0) * reach;
            let (y, z) = (-sag * (1.0 - t * t) - under, t * LEAF * k);
            [(-wide, thick), (wide, thick), (wide, -thick), (-wide, -thick)].map(|(x, up)| v(x, y + up, z)).to_vec()
        }).collect();
        for two in rows.windows(2) {
            for a in 0..4 {
                let b = (a + 1) % 4;
                m.quad(two[1][a], two[1][b], two[0][b], two[0][a], color);
            }
        }
        let (first, last) = (&rows[0], &rows[STEPS]);
        m.quad(first[0], first[1], first[2], first[3], color).quad(last[3], last[2], last[1], last[0], color);
    }
    m
}

/// It hangs down that far. Few turns of thick wire, or it is a smudge from further away.
fn coil(long: f32) -> Shape {
    const TURNS: f32 = 4.0;
    const STEPS: usize = 44;
    const SIDES: usize = 6;
    let rows: Vec<Vec<Vec3>> = (0..=STEPS).map(|i| {
        let t = i as f32 / STEPS as f32;
        let a = t * TURNS * TAU;
        (0..=SIDES).map(|j| {
            let (sin, cos) = ((j % SIDES) as f32 / SIDES as f32 * TAU).sin_cos();
            v(a.cos(), 0.0, a.sin()) * (0.070 + 0.015 * cos) + Vec3::Y * (0.015 * sin - long * (1.0 - t))
        }).collect()
    }).collect();
    let mut m = Shape::new();
    m.skin(&rows, |_, _| Some(LIGHT));
    m
}

// --------------------------------------------------------- Under cars that drive

/// What a car is that is lifted. Whoever draws one says so, and gets what is under it.
#[derive(Component, Clone, Copy, Default, PartialEq)]
pub struct Lifted(pub Option<CarKind>);

/// Something under a car. The numbers are those of the axle, the front one first.
#[derive(Component, Clone, Copy)]
enum Part {
    Frame,
    Axle(usize),
    Spring(usize, f32),
}

type Look3d<'a> = (Entity, &'a Lifted, Option<&'a Children>, Option<&'a MeshMaterial3d<Ghost>>);

/// Puts it there, and takes it away with the car that it belonged to.
fn fit(
    mut commands: Commands,
    look: Res<Look>,
    mut meshes: ResMut<Assets<Mesh>>,
    cars: Query<Look3d, Changed<Lifted>>,
    parts: Query<(), With<Part>>,
    mut made: Local<HashMap<CarKind, Vec<(Part, Handle<Mesh>, Transform)>>>,
) {
    for (car, lifted, children, ghost) in &cars {
        children.iter().flat_map(|all| all.iter()).filter(|c| parts.contains(*c)).for_each(|old| commands.entity(old).despawn());
        let Some((kind, raise)) = lifted.0.and_then(|kind| Some((kind, of(kind)?))) else { continue };
        let all = made.entry(kind).or_insert_with(|| raise.parts(kind).into_iter().map(|(part, shape, place)| (part, meshes.add(shape.build()), place)).collect());
        for (part, mesh, place) in all.iter() {
            // They are in the shadow of the car anyway.
            let range = VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(0.0, FAR) };
            let mut it = commands.spawn((*part, Mesh3d(mesh.clone()), *place, range, NotShadowCaster, ChildOf(car)));
            match ghost {
                // Thins out with the car.
                Some(skin) => it.insert(skin.clone()),
                None => it.insert(MeshMaterial3d(look.ink.clone())),
            };
        }
    }
}

type Wheels<'w, 's> = Query<'w, 's, (&'static Transform, Option<&'static RoadWheel>, Option<&'static view::Wheel>), (Or<(With<RoadWheel>, With<view::Wheel>)>, Without<Part>)>;

/// Keeps the axles on their wheels, and the springs between those and the body.
fn follow(cars: Query<(&Lifted, &Children)>, wheels: Wheels, mut parts: Query<(&Part, &mut Transform)>) {
    for (lifted, children) in &cars {
        let Some((kind, raise)) = lifted.0.and_then(|kind| Some((kind, of(kind)?))) else { continue };
        let mut hubs = [[None; 2]; 2];
        for (place, own, other) in children.iter().filter_map(|c| wheels.get(c).ok()) {
            let which = own.map(|w| w.which).or(other.map(|w| w.1)).filter(|i| *i < 4);
            if let Some(i) = which {
                hubs[i / 2][i % 2] = Some(place.translation);
            }
        }
        let axles: [Transform; 2] = std::array::from_fn(|i| {
            let rest = raise.hub(kind, i);
            let [Some(left), Some(right)] = hubs[i] else { return Transform::from_translation(rest) };
            let (middle, across) = ((left + right) / 2.0, right - left);
            // It tips a little, so that its shaft still comes out of the gearbox.
            let way = |hub: Vec3| { let to = raise.output(i) - hub; (to.y / to.z).atan() };
            let tips = Quat::from_rotation_x(way(rest) - way(middle));
            Transform::from_translation(middle).with_rotation(Quat::from_rotation_z((across.y / across.x.max(0.1)).atan()) * tips)
        });
        for child in children.iter() {
            let Ok((part, mut place)) = parts.get_mut(child) else { continue };
            match *part {
                Part::Frame => {}
                Part::Axle(i) => *place = axles[i],
                Part::Spring(i, side) => {
                    let (body, axle) = raise.spring(kind, i, side);
                    let long = body.y - (raise.hub(kind, i) + axle).y;
                    // A leaf that is pushed flat stays flat.
                    place.scale.y = ((body.y - (axles[i] * axle).y) / long).max(0.1);
                }
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    // Once nothing moves the wheels any more.
    app.add_systems(Update, (fit, follow).chain().after(Draw).after(Remotes).after(hop).in_set(Cast));
}
