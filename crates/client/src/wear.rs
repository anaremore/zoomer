//! What broken cars look like. Panels dent, hang loose and come off in steps, tires go
//! flat, and engines smoke. Works on the finished shape of any car, so nothing has to be
//! made twice, and new cars break like the rest. See `sim::Damage`.

use std::collections::HashMap;

use bevy::{
    prelude::*,
    tasks::{Task, block_on, poll_once},
};
use sim::{CarKind, Damage, Kind, Part};

use crate::{
    Game,
    art::{Rgb, Shape, scatter},
    bikes, cart, fleet,
    legends::albatross,
    losses::Sort,
    net::Session,
    rides,
    rough::crew,
    scene::{CHROME, DARK, Look, PlayerCar, TrafficBody},
    shop::Wear,
    trim,
};

/// What is behind a panel that has come off.
const BARE: Rgb = 0x4A4160;

/// Everything about damage that shows on the outside, as one number. 0 is whole.
/// `tires` is for cars whose wheels are part of the shape.
pub fn looks(damage: &Damage, tires: bool) -> u16 {
    if damage.is_whole() {
        return 0;
    }
    let panels = Part::PANELS.iter().fold(0, |all, p| all << 2 | u16::from(damage.step(*p)));
    let flats = Part::TIRES.iter().fold(0, |all, p| all << 1 | u16::from(damage.step(*p) == 2));
    panels << 4 | if tires { flats } else { 0 }
}

fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much a point belongs to a panel, 0..1. `at` counts in half sizes of the car,
/// with the front at -1.
fn belongs(panel: Part, at: Vec3, slim: bool) -> f32 {
    // Bumpers and doors, not the roof.
    let low = 1.0 - smooth(0.62, 0.95, at.y);
    low * match panel {
        // The nose of a bike is the shield in front of the legs.
        Part::Nose if slim => smooth(0.30, 0.46, -at.z),
        Part::Nose => smooth(0.62, 0.98, -at.z),
        Part::Tail => smooth(0.66, 0.98, at.z),
        _ => {
            let side = if panel == Part::Left { -at.x } else { at.x };
            smooth(0.55, 0.92, side) * (1.0 - smooth(0.3, 0.56, at.z.abs()))
        }
    }
}

/// What dents have to leave alone: whoever sits in there and what the roof stands on are drawn apart from the body, and know
/// nothing of its dents.
struct Posts {
    /// The height of their feet, and how far ahead the windshield begins.
    belt: f32,
    front: f32,
    /// Where they stand along the car.
    feet: Vec<f32>,
}

impl Posts {
    fn of(kind: CarKind) -> Option<Self> {
        if let Some(top) = fleet::windows(kind) {
            return Some(Self { belt: top.y.0, front: top.low.1, feet: top.feet() });
        }
        // Those of the others are part of the body, and bend with it.
        let ((belt, front), ..) = rides::windshield(kind)?;
        Some(Self { belt, front, feet: Vec::new() })
    }

    /// How much of a dent there is, 0..1: none around the foot of a post. It changes slowly, or letters and stripes would
    /// sink into the metal they are on.
    fn spare(&self, p: Vec3) -> f32 {
        let near = self.feet.iter().map(|z| (p.z - z).abs()).fold(f32::MAX, f32::min);
        smooth(0.02, 0.60, (near - 0.08).max(0.0).hypot((self.belt - p.y).max(0.0)))
    }

    /// How deep the nose goes in at most, as the dashboard is right behind the windshield. Crumpled metal gets nearly
    /// twice as far as that. Lower than the dashboard there is more room.
    fn room(&self, p: Vec3) -> f32 {
        (self.front - 0.015 - p.z).max(0.0) * 0.52 + smooth(0.45, 0.80, self.belt - p.y) * 0.13
    }
}

/// Noise without steps, -0.5..0.5 along each axis. What lies close together moves together,
/// so that lamps and stripes stay on the metal they are on.
fn crumple(p: Vec3) -> Vec3 {
    let cell = p.floor();
    let t = p - cell;
    let corner = |x: i32, y: i32, z: i32| {
        let c = cell.as_ivec3() + IVec3::new(x, y, z);
        let r = |k: i32| scatter(c.x.wrapping_mul(31) ^ c.y.wrapping_mul(7), c.z.wrapping_mul(17) ^ k) - 0.5;
        Vec3::new(r(1), r(2), r(3))
    };
    let along = |y, z| corner(0, y, z).lerp(corner(1, y, z), t.x);
    along(0, 0).lerp(along(1, 0), t.y).lerp(along(0, 1).lerp(along(1, 1), t.y), t.z)
}

/// The same car after what it has been through. `(half width, height, half length)`.
pub fn batter(whole: &Shape, kind: Kind, damage: &Damage, tires: bool) -> Shape {
    let mut m = bent(whole, kind, damage, tires);
    hang_all(&mut m, whole, kind, damage);
    m
}

/// A bike, with its wheels in the middle.
fn is_slim((w, ..): (f32, f32, f32)) -> bool {
    w < 0.5
}

/// Half the width of a car at its doors. Open racers are much narrower than their wheels stand.
fn waist(whole: &Shape, (w, h, l): (f32, f32, f32)) -> f32 {
    let doors = whole.points().filter(|p| p.z.abs() < l * 0.3 && p.y > h * 0.2 && p.y < h * 0.5);
    let doors = doors.fold(0.0f32, |most, p| most.max(p.x.abs()));
    if doors > 0.1 && doors < w * 0.8 { doors } else { w }
}

/// What came loose, but not off.
pub fn hang_all(m: &mut Shape, whole: &Shape, kind: Kind, damage: &Damage) {
    let size = kind.size();
    let loose = || Part::PANELS.into_iter().filter(|p| damage.step(*p) == 2);
    if loose().next().is_none() {
        return;
    }
    let sort = Sort::of(kind, whole);
    if loses(sort) {
        for panel in loose() {
            if let Some([_, hangs, _]) = sort.places(panel) {
                m.add(&sort.take_off(&mut whole.clone(), panel, BARE), hangs);
            }
        }
        return;
    }
    let (side, (_, h, l)) = (waist(whole, size), size);
    let half = Vec3::new(side, h, l);
    // Bikes have nothing that hangs loose.
    for panel in loose().filter(|_| !is_slim(size)) {
        hang(m, panel, (side, h, l), whole.paint_at(|p| belongs(panel, p / half, false) > 0.6));
    }
}

/// Whether it loses parts of its own instead of steel bumpers and doors.
fn loses(sort: Sort) -> bool {
    sort.places(Part::Nose).is_some()
}

/// Whether what hangs there touches the road. A bumper does.
pub fn drags(kind: CarKind, part: Part) -> bool {
    kind != CarKind::Albatross || part != Part::Tail
}

/// Half the width of a car where people stand beside it. The wheels of some are far out.
pub fn girth(sort: Sort, kind: Kind) -> f32 {
    if sort == Sort::Of(CarKind::Albatross) { 0.62 } else { sort.size(kind).0 }
}

/// The same without what hangs from it.
pub fn bent(whole: &Shape, kind: Kind, damage: &Damage, tires: bool) -> Shape {
    eased(whole, kind, damage, tires, None)
}

/// And with only this share left of the dents in one panel, for whoever hammers them out.
pub fn eased(whole: &Shape, kind: Kind, damage: &Damage, tires: bool, ease: Option<(Part, f32)>) -> Shape {
    let sort = Sort::of(kind, whole);
    let size = sort.size(kind);
    let (w, h, l) = size;
    // Who rides a bike sees its dial in one that is always whole, so the one on the outside stays inside of that.
    let dial = bikes::dial_at(kind.car());
    let posts = Some(kind).filter(|k| *k != Kind::Dumper && sort != Sort::LargeCart).and_then(|k| Posts::of(k.car()));
    let (side, slim) = (waist(whole, size), is_slim(size));
    let half = Vec3::new(side, h, l);
    // Long vehicles have large panels, and nobody needs more detail in those.
    let size = (l * 0.1).clamp(0.22, 0.6);
    // What came off is not there to be bent.
    let own = loses(sort);
    let mut left = whole.clone();
    if own {
        for panel in Part::PANELS.into_iter().filter(|p| damage.step(*p) >= 2) {
            sort.take_off(&mut left, panel, BARE);
        }
    }
    let fine = left.refined(size);
    // Dents are larger than the pieces, or stripes would be pushed through the metal they are on.
    let dents = (0.55 / size).min(2.4);
    let bent: Vec<(Part, u8)> =
        Part::PANELS.into_iter().map(|p| (p, damage.step(p))).filter(|p| p.1 > 0).collect();
    let flat: Vec<Part> = Part::TIRES.into_iter().filter(|p| tires && damage.step(*p) == 2).collect();
    // The road under it, which is further down for a lifted one.
    let road = if flat.is_empty() { 0.0 } else { whole.points().map(|p| p.y).fold(0.0, f32::min) };
    let mut m = fine.moved(|p| {
        let at = p / half;
        let mut to = p;
        for &(panel, step) in &bent {
            let much = belongs(panel, at, slim) * dial.map_or(1.0, |d| smooth(0.08, 0.20, p.distance(d))) * posts.as_ref().map_or(1.0, |it| it.spare(p));
            let much = match sort {
                // Its long tail has a pack under it that stays where it is, so there is not much room for a dent.
                Sort::Of(CarKind::Albatross) => much * (1.0 - albatross::stays(p)) * if panel == Part::Tail { 0.3 } else { 1.0 },
                // Its wheels are right behind its corners.
                _ if sort.is_cart() => much * cart::room(panel, p / sort.scale()),
                _ => much,
            };
            if much <= 0.0 {
                continue;
            }
            let deep = much * [0.0, 0.07, 0.11, 0.14][step as usize] * if panel == Part::Nose || panel == Part::Tail {
                l.min(3.0)
            } else {
                side * 1.1
            };
            let deep = posts.as_ref().filter(|_| panel == Part::Nose).map_or(deep, |it| deep.min(it.room(p)));
            let deep = deep * ease.filter(|e| e.0 == panel).map_or(1.0, |e| e.1);
            let wild = crumple(p * dents) * Vec3::new(1.0, 0.8, 1.0) * deep * 1.7;
            to += wild + match panel {
                Part::Nose => Vec3::Z * deep,
                Part::Tail => Vec3::NEG_Z * deep,
                Part::Left => Vec3::X * deep,
                _ => Vec3::NEG_X * deep,
            };
        }
        for tire in &flat {
            let (x, z) = tire.place();
            let wheel = if slim { p.x.abs() < 0.08 } else { p.x / w * x > 0.62 } && (at.z + z).abs() * l < 0.62 && p.y - road < 0.62 && p.y < h * 0.5;
            if wheel {
                to.y -= (to.y - road) * 0.2;
                to.x += if slim { p.x * 0.3 } else { x * 0.05 * (1.0 - (p.y - road) / 0.62) };
            }
        }
        to.y = to.y.max(p.y.min(0.06));
        to
    });
    m.repaint(|p| {
        // Nothing is behind a door that stands open, either.
        let bare = |panel: Part, step: u8| step == 3 || step == 2 && !slim && matches!(panel, Part::Left | Part::Right);
        let gone = |(panel, step): &(Part, u8)| bare(*panel, *step) && belongs(*panel, p / half, slim) > 0.45;
        (!own && bent.iter().any(gone)).then_some(BARE)
    });
    m
}

/// A bumper with one end on the road, or a door that stands open.
fn hang(m: &mut Shape, panel: Part, size: (f32, f32, f32), paint: [f32; 4]) {
    let (piece, place) = piece(panel, size, paint);
    m.add(&piece, place);
}

/// What hangs from a car, for whoever puts it back, and where it hangs.
pub fn loose(whole: &Shape, kind: Kind, panel: Part) -> (Shape, Transform) {
    let sort = Sort::of(kind, whole);
    if let Some([_, hangs, _]) = sort.places(panel) {
        return (sort.take_off(&mut whole.clone(), panel, BARE), hangs);
    }
    let size = kind.size();
    let (side, (_, h, l)) = (waist(whole, size), size);
    let half = Vec3::new(side, h, l);
    piece(panel, (side, h, l), whole.paint_at(|p| belongs(panel, p / half, is_slim(size)) > 0.6))
}

/// About where it hangs, for whoever can't wait for the shape.
pub fn hanging(sort: Sort, kind: Kind, panel: Part) -> Transform {
    sort.places(panel).map(|all| all[1]).unwrap_or_else(|| piece(panel, kind.size(), [0.0; 4]).1)
}

/// Where a part of its own belongs, and how it lies on the road.
pub fn home(sort: Sort, panel: Part) -> Option<(Transform, Transform)> {
    let [home, _, lies] = sort.places(panel)?;
    Some((home, lies))
}

fn piece(panel: Part, (w, h, l): (f32, f32, f32), paint: [f32; 4]) -> (Shape, Transform) {
    let mut piece = Shape::new();
    let place = match panel {
        Part::Nose | Part::Tail => {
            piece.cube(Vec3::ZERO, Vec3::new(w * 1.86, 0.17, 0.09), CHROME);
            piece.cube(Vec3::Y * -0.045, Vec3::new(w * 1.8, 0.05, 0.1), DARK);
            let (way, tilt): (f32, f32) = if panel == Part::Nose { (-1.0, 0.17) } else { (1.0, -0.19) };
            let drop = (w * tilt.abs()).min(0.24);
            Transform::from_xyz(0.03, 0.14 + drop, way * (l + 0.03))
                .with_rotation(Quat::from_rotation_z(drop.atan2(w) * tilt.signum()) * Quat::from_rotation_y(0.05 * tilt.signum()))
        }
        _ => {
            let (long, tall) = ((l * 0.42).min(1.3), (h * 0.34).min(0.75));
            let side = if panel == Part::Left { -1.0 } else { 1.0 };
            // Hinged at its front edge.
            piece.cube(Vec3::new(0.0, 0.0, long / 2.0), Vec3::new(0.05, tall, long), CHROME);
            piece.recolor(paint);
            piece.cube(Vec3::new(-side * 0.03, 0.0, long / 2.0), Vec3::new(0.03, tall * 0.8, long * 0.85), DARK);
            Transform::from_xyz(side * w * 0.99, 0.32 + tall / 2.0, -long * 0.55)
                .with_rotation(Quat::from_rotation_y(side * 0.34) * Quat::from_rotation_x(0.07))
        }
    };
    (piece, place)
}

/// How the car sags towards its flat tires: rolled and pitched, in radians.
pub fn sag(damage: &Damage) -> Quat {
    if damage.is_whole() {
        return Quat::IDENTITY;
    }
    let (mut roll, mut pitch) = (0.0, 0.0);
    for tire in Part::TIRES.into_iter().filter(|p| damage.step(*p) == 2) {
        let (x, z) = tire.place();
        roll -= x * 0.022;
        pitch -= z.signum() * 0.009;
    }
    Quat::from_rotation_z(roll) * Quat::from_rotation_x(pitch)
}

/// A flat tire sits lower and bulges: how far down as a share of its radius, and the size.
pub fn flat(damage: &Damage, wheel: usize) -> Option<(f32, Vec3)> {
    let tire = Part::TIRES.get(wheel)?;
    (damage.step(*tire) == 2).then_some((0.2, Vec3::new(1.25, 0.8, 0.8)))
}

/// The player's car as it left the garage, to break from.
#[derive(Component)]
pub struct Whole(pub Shape);

/// What a broken car is, and how it looks.
type Key = (Kind, u32, u32, Wear, u16);

/// Shapes of broken cars that were needed lately. They are made on another thread, as nobody drives on while that takes.
#[derive(Resource, Default)]
pub struct Yard {
    made: HashMap<Key, Handle<Mesh>>,
    works: Vec<(Key, Task<Mesh>)>,
}

/// Nobody sees more different wrecks than this for long.
const KEPT: usize = 48;

impl Yard {
    /// `which` tells apart cars that look different for some other reason, and `on` is what somebody bought for it.
    /// None as long as it isn't done: until then it looks as before, and one asks again. What nobody has seen yet can't look
    /// as before, so whoever shows that will `wait`.
    pub fn get(
        &mut self,
        meshes: &mut Assets<Mesh>,
        (kind, color, which, on): (Kind, u32, u32, Wear),
        damage: &Damage,
        (tires, wait): (bool, bool),
        whole: impl FnOnce() -> Shape + Send + 'static,
    ) -> Option<Handle<Mesh>> {
        let key = (kind, color, which, on, looks(damage, tires));
        if let Some(done) = self.made.get(&key) {
            return Some(done.clone());
        }
        let i = self.works.iter().position(|w| w.0 == key).unwrap_or_else(|| {
            let damage = *damage;
            self.works.push((key, crate::exact::aside(async move { batter(&whole(), kind, &damage, tires).build() })));
            self.works.len() - 1
        });
        let work = &mut self.works[i].1;
        let mesh = if wait { block_on(work) } else { block_on(poll_once(work))? };
        Some(self.keep(meshes, i, mesh))
    }

    fn keep(&mut self, meshes: &mut Assets<Mesh>, i: usize, mesh: Mesh) -> Handle<Mesh> {
        if self.made.len() >= KEPT {
            self.made.clear();
        }
        let (key, _) = self.works.swap_remove(i);
        let mesh = meshes.add(mesh);
        self.made.insert(key, mesh.clone());
        // What nobody asked for again has been overtaken by worse.
        if self.works.len() > KEPT {
            self.works.clear();
        }
        mesh
    }
}

/// The player's own car.
pub fn own(
    game: Res<Game>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut car: Query<(Entity, &Whole, &mut Mesh3d), With<PlayerCar>>,
    mut shown: Local<Option<(Entity, u16)>>,
    mut work: Local<Option<(Entity, Task<Mesh>)>>,
) {
    let (Ok((entity, whole, mut mesh)), car) = (car.single_mut(), &game.world.car) else { return };
    if let Some(done) = work.as_mut().and_then(|(of, task)| Some((*of, block_on(poll_once(task))?))) {
        *work = None;
        if done.0 == entity {
            mesh.0 = meshes.add(done.1);
        }
    }
    let now = (entity, looks(&car.damage, false));
    let before = shown.replace(now);
    // It comes out of the garage whole.
    if before == Some(now) || now.1 == 0 && before.is_none_or(|b| b.0 != entity) {
        return;
    }
    let kind = Kind::Own(car.kind);
    // Not while the picture waits: a dent may come a moment after the bang. Newer damage
    // takes the place of what isn't done yet.
    let (whole, damage) = (whole.0.clone(), car.damage);
    let build = async move { if now.1 == 0 { whole.build() } else { batter(&whole, kind, &damage, false).build() } };
    *work = Some((entity, crate::exact::aside(build)));
}

/// Whoever is slower than this may get out any moment.
const NEARLY_STOPPED: f32 = 8.0;

/// Cars that somebody left on the road.
pub fn parked(
    game: Res<Game>,
    (look, session): (Res<Look>, Res<Session>),
    club: Res<crew::Club>,
    mut yard: ResMut<Yard>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut bodies: Query<(&TrafficBody, &mut Mesh3d)>,
    mut shown: Local<Vec<(u32, (u16, Wear))>>,
) {
    let w = &game.world;
    // Players' own cars have on what was bought for them.
    let on = |vehicle: u32| {
        let slot = vehicle.checked_sub(w.own(0)).unwrap_or(u32::MAX) as usize;
        look.wears.get(slot).map_or(Wear::default(), |on| on.of_car())
    };
    let dressed = |vehicle: u32| match w.traffic.vehicles[vehicle as usize].kind {
        Kind::Own(car) if on(vehicle) != Wear::default() => Some(car),
        _ => None,
    };
    // What it is, and how one is made that has nothing broken.
    let whole = |vehicle: u32| {
        let v = w.traffic.vehicles[vehicle as usize];
        let (on, dressed, club) = (on(vehicle), dressed(vehicle), crew::style(w, vehicle));
        let which = if club.is_some() { vehicle } else { u32::MAX };
        ((v.kind, v.color, which, on), move || match (club, dressed) {
            (Some(style), _) => rides::rolling(crew::taken(style), crew::wheels()),
            (_, Some(car)) => trim::parked(car, rides::own_paint(car, v.color), on),
            _ => rides::shape(v.kind, v.color),
        })
    };
    // As soon as somebody in a broken car is about to stop, so that it is there when they get out.
    let me = (w.foot.is_none() && w.car.speed.abs() < NEARLY_STOPPED).then_some((w.ride, w.car.damage));
    let others = session.remotes.iter().filter(|r| r.foot.is_none() && r.car_speed.abs() < NEARLY_STOPPED).map(|r| (r.ride, r.damage));
    for (vehicle, damage) in me.into_iter().chain(others) {
        if looks(&damage, true) != 0 && (vehicle as usize) < w.traffic.vehicles.len() {
            let (what, make) = whole(vehicle);
            yard.get(&mut meshes, what, &damage, (true, false), make);
        }
    }
    let mut now: Vec<(u32, (u16, Wear))> = w
        .loose
        .iter()
        .filter_map(|l| Some((l.vehicle, (looks(&l.empty?.damage, true), on(l.vehicle)))))
        .filter(|l| l.1.0 != 0)
        .collect();
    if *shown == now {
        return;
    }
    let before = shown.clone();
    for (body, mut mesh) in &mut bodies {
        let vehicle = body.0 as u32;
        let at = |all: &[(u32, (u16, Wear))]| all.iter().position(|l| l.0 == vehicle);
        let (was, is) = (at(&before).map(|i| before[i].1), at(&now).map(|i| now[i].1));
        if was == is {
            continue;
        }
        let v = w.traffic.vehicles[body.0];
        let on = on(vehicle);
        let ordinary = || look.bodies.get(&(v.kind, rides::style(v.kind, v.color))).cloned();
        let want = match w.loose_at(body.0).and_then(|l| l.empty).map(|e| e.damage).filter(|_| is.is_some()) {
            Some(damage) => {
                let (what, make) = whole(vehicle);
                let done = yard.get(&mut meshes, what, &damage, (true, was.is_none()), make);
                if let (None, Some(was), Some(i)) = (&done, was, at(&now)) {
                    // It looks as before for a moment.
                    now[i].1 = was;
                }
                done
            }
            None => match dressed(vehicle) {
                Some(car) => Some(meshes.add(trim::parked(car, rides::own_paint(car, v.color), on).build())),
                None => club.taken(body.0, v.color).map(|it| it[0].clone()).or_else(ordinary),
            },
        };
        if let Some(want) = want {
            mesh.0 = want;
        }
    }
    *shown = now;
}

/// Where a part is on a car, in the car's own space and at a height that suits it.
pub fn spot(kind: CarKind, part: Part) -> Vec3 {
    let spec = kind.spec();
    let (x, z) = part.place();
    if let Some(make) = bikes::make(kind) {
        let (b, side) = (make.bench, Vec3::new(x, 1.0, 1.0));
        return match part {
            Part::Engine => b.engine * side,
            Part::Steering => make.grip * side,
            Part::Drivetrain => b.chain * side,
            Part::Nose => b.nose,
            Part::Tail => b.tail,
            Part::Left | Part::Right => b.side * side,
            _ => Vec3::new(0.0, 0.15, if z > 0.0 { make.fit.front.1 } else { make.rear.0 }),
        };
    }
    if (kind, part) == (CarKind::Albatross, Part::Engine) {
        // It is far behind the nose. From beside the front seam of the bonnet one can just reach it, by the rules.
        return Vec3::new(0.0, 0.85, albatross::BONNET.0);
    }
    let y = if part.is_tire() { 0.15 } else { (spec.height * 0.55).min(1.2) };
    Vec3::new(x * spec.half_width, y, -z * spec.half_length * if part == Part::Engine { 0.8 } else { 1.0 })
}

/// What to call a part.
pub fn name(kind: CarKind, part: Part) -> &'static str {
    match part {
        Part::FrontLeft | Part::FrontRight if kind.is_bike() => "front tire",
        Part::RearLeft | Part::RearRight if kind.is_bike() => "rear tire",
        Part::Nose if kind.is_bike() => "front fender",
        Part::Tail if kind.is_bike() => "tail",
        Part::Drivetrain if kind.is_bike() => "drive belt",
        Part::Steering if kind.is_bike() => "handlebars",
        Part::FrontLeft => "front left tire",
        Part::FrontRight => "front right tire",
        Part::RearLeft => "rear left tire",
        Part::RearRight => "rear right tire",
        Part::Engine => "engine",
        Part::Drivetrain => "drivetrain",
        Part::Steering => "steering",
        Part::Nose => "front bumper",
        Part::Tail => "rear bumper",
        Part::Left => "left side",
        Part::Right => "right side",
    }
}

/// Where to stand to repair it.
pub fn whereabouts(kind: CarKind, part: Part) -> &'static str {
    match part {
        Part::Steering | Part::Nose if kind.is_bike() => "from the front",
        Part::Engine | Part::Drivetrain if kind.is_bike() => "from the side",
        Part::Engine | Part::Steering | Part::Nose => "at the hood",
        Part::Drivetrain | Part::Tail => "at the back",
        Part::Left | Part::Right => "at the side",
        _ => "at the wheel",
    }
}

/// `engine=90,front-left=80`, to see a broken car without breaking one.
pub fn parse(text: &str) -> Damage {
    let mut damage = Damage::default();
    for (name, level) in text.split(',').filter_map(|p| p.split_once('=')) {
        let part = match name {
            "front-left" => Part::FrontLeft,
            "front-right" => Part::FrontRight,
            "rear-left" => Part::RearLeft,
            "rear-right" => Part::RearRight,
            "engine" => Part::Engine,
            "drivetrain" => Part::Drivetrain,
            "steering" => Part::Steering,
            "nose" => Part::Nose,
            "tail" => Part::Tail,
            "left" => Part::Left,
            "right" => Part::Right,
            _ => continue,
        };
        damage.set(part, level.parse().unwrap_or(0));
    }
    damage
}
