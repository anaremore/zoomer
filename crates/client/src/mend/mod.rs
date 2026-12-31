//! Repairs, for everybody to see: who works on which part of which car, with what in their hands, and how
//! the car looks meanwhile. Others only say that they are busy, so the part follows from where they stand
//! and what is broken there. `acts` has the movements, `tools` what they hold.

mod acts;
mod rehearsal;
mod tools;

use std::collections::HashMap;

use bevy::{
    camera::visibility::RenderLayers,
    prelude::*,
    tasks::{Task, block_on, poll_once},
};
use sim::{Act, Body, Damage, Life, Part, Phase, Walker, World};

use crate::{
    Game,
    art::{Facet, Shape},
    audio::{Noise, Play, hidden, shots},
    bikes,
    clips::Cast,
    doors::{self, entry::{Path, ease, picked_up}, swing::{self, Doors, Stand, Swung}},
    epic::puffs::{self, Kind as Puffed, Puff, Puffs},
    foot::Key,
    garage,
    losses::Sort,
    net::{Session, Status, view},
    people::{parts, rig::{Frame, Pose}, walk},
    scene::{Draw, Look, TrafficBody},
    tuning::{Lows, down},
    wear,
};
use acts::{Bay, Bike, Cue, LASTS, PATS, Plan, Site};
use tools::Thing;

pub fn plugin(app: &mut App) {
    app.init_resource::<Repairs>()
        .add_systems(Update, (follow, dress).chain().after(Swung).after(Draw).after(view::Remotes).before(crate::foot::Figures).before(puffs::Drawn).in_set(Cast));
    rehearsal::plugin(app);
}

/// Seconds in which everything is back where it was when somebody just walks off.
const DROPS: f32 = 0.22;
/// Seconds that it takes to stand a bike on its wheels, and until it lies on the road again when they leave.
const LIFTS: f32 = 0.75;
const FALLS: f32 = 0.35;
/// Nobody sees more than that from further away.
const FAR: f32 = 120.0;
/// Finished cars in pieces that are kept, for the next time.
const KEPT: usize = 4;

/// Somebody at work.
struct Job {
    vehicle: u32,
    plan: Plan,
    frame: Frame,
    /// Where they were when they began, and since when they are at it.
    from: Transform,
    since: f32,
    /// The bike lay on its side, and has to be picked up first: how, from where, and how long that takes.
    lift: Option<(Path, Transform, f32)>,
    /// How long the way there takes.
    walks: f32,
    /// How long the whole thing takes, by the rules.
    takes: f32,
    /// How far the repair is by the rules, and how far it was when they began.
    done: f32,
    began: f32,
    /// How far it is shown to be, and when that was last looked at.
    shown: f32,
    cues: Vec<(f32, Cue, Vec3)>,
    /// Seconds since it was finished.
    proud: Option<f32>,
    /// Until the next click of a spanner.
    click: f32,
    now: (Pose, Transform),
    things: Vec<(Thing, Transform)>,
}

/// What a car in pieces is made from.
#[derive(Clone, Copy, PartialEq)]
struct Order {
    stand: Stand,
    part: Part,
    damage: Damage,
    /// See `Doors::cut`.
    door: Option<(f32, bool)>,
}

struct Kit<T> {
    stages: Vec<T>,
    hood: Option<(T, T)>,
    things: Vec<(Thing, T)>,
    /// Where the hood opens, and where a loose panel is and belongs.
    bay: Option<Bay>,
    piece: Option<(Transform, Transform)>,
}

enum Work {
    Busy(Task<Kit<Mesh>>),
    Done(Kit<Handle<Mesh>>),
}

/// A car that is drawn in pieces for now.
struct Bench {
    host: Entity,
    order: Order,
    stage: usize,
    body: Entity,
    lid: Option<Entity>,
    others: Vec<Entity>,
    things: HashMap<Thing, Entity>,
    /// How far the hood is open, how the car stands, and how much of that is left when nobody holds it.
    lid_share: f32,
    tilt: Transform,
    left: f32,
    bay: Option<Bay>,
    piece: Option<(Transform, Transform)>,
}

#[derive(Resource, Default)]
pub struct Repairs {
    jobs: HashMap<Key, Job>,
    benches: HashMap<u32, Bench>,
    kits: Vec<(Order, Work)>,
    tools: HashMap<Thing, Handle<Mesh>>,
    /// Where the cars are drawn that somebody is busy with, as they stand on their wheels, and as high as they were built:
    /// from there the road is where one expects it.
    cars: HashMap<u32, Transform>,
    /// Bikes that lay on the road, and how far they have been picked up.
    held: HashMap<u32, f32>,
    dt: f32,
    noise: Option<Noise>,
}

impl Repairs {
    /// How much a car still smokes that somebody works on: 1 is as ever.
    pub fn smoke(&self, vehicle: u32) -> f32 {
        let at_it = self.jobs.values().find(|j| j.vehicle == vehicle && j.plan.part == Part::Engine);
        at_it.map_or(1.0, |j| 1.0 - ease(0.1, 0.8, j.shown))
    }

    /// Where somebody is who repairs a car: their limbs, and their place in the world.
    pub fn pose(&self, key: Key) -> Option<(Pose, Transform)> {
        let it = self.jobs.get(&key)?;
        Some((it.now.0, *self.cars.get(&it.vehicle)? * it.now.1))
    }
}

/// The middle of a wheel in the car's own space, its radius and its width.
fn hub(stand: &Stand, part: Part) -> (Vec3, f32, f32) {
    let (x, front) = part.place();
    let kind = stand.kind.car();
    let turning = stand.wheels();
    // Those of a bike are in the middle.
    let own = turning.iter().find(|(at, _)| (at.x * x > 0.0 || kind.is_bike()) && at.z * front < 0.0);
    if let Some((at, wheel)) = own {
        let (low, high) = wheel.bounds();
        return (*at, at.y - stand.drop(), high.x - low.x);
    }
    let (wide, z, radius) = garage::fit(kind).front;
    (Vec3::new(x * wide, radius, -z.abs() * front.signum()), radius, 0.27)
}

/// Where somebody is from a car, in its own space.
fn local(b: &Body, x: f32, s: f32) -> Vec3 {
    let ((sin, cos), dx, ds) = (b.yaw.sin_cos(), x - b.x, s - b.s);
    Vec3::new(dx * cos - ds * sin, 0.0, -(dx * sin + ds * cos))
}

/// The other way round: across and along the road.
fn beside(b: &Body, at: Vec3) -> (f32, f32) {
    let (sin, cos) = b.yaw.sin_cos();
    (b.x + at.x * cos - at.z * sin, b.s - at.x * sin - at.z * cos)
}

/// What somebody else repairs, of whom we only know that they do. As in `World::work_at_hand`, but of two
/// parts that are about as near it is the one that needs it more.
fn guess(damage: &Damage, b: &Body, walker: &Walker) -> Option<Part> {
    let far = |p: Part| (p.distance(b, walker) / 0.25).round() as i32;
    let near = Part::ALL.into_iter().filter(|p| damage.step(*p) > 0 && p.distance(b, walker) < Part::reach(b) + 0.15);
    near.min_by_key(|p| (p.is_panel(), far(*p), u8::MAX - damage.level(*p)))
}

/// Whether another vehicle is there.
fn taken(w: &World, vehicle: u32, x: f32, s: f32) -> bool {
    let near = (0..w.traffic.vehicles.len()).filter(|i| *i != vehicle as usize).filter_map(|i| w.vehicle(i));
    near.filter(|b| (b.s - s).abs() < 12.0).any(|b| {
        let at = local(&b, x, s);
        at.x.abs() < b.half_width + 0.2 && at.z.abs() < b.half_length + 0.2
    })
}

fn plan(w: &World, vehicle: u32, b: &Body, damage: &Damage, part: Part, here: Vec3, stand: &Stand, hole: bool) -> Plan {
    let kind = stand.kind.car();
    let sort = Sort::from(stand.cabin());
    let (half_width, height, half_length) = sort.size(stand.kind);
    let size = Vec3::new(half_width, height, half_length);
    let girth = wear::girth(sort, stand.kind);
    let bay = doors::bonnet(kind).filter(|_| stand.club.is_none() && matches!(part, Part::Engine | Part::Steering)).map(|((front, back), wide, low)| Bay {
        // Close enough until it is cut out.
        hinge: Vec3::new(0.0, low + 0.12, back),
        lip: Vec3::new(0.0, -0.08, front - back),
        wide,
    });
    // They stand on the road, and a low car is closer to it than its own space says.
    let drop = Vec3::Y * stand.drop();
    let bay = bay.map(|b| Bay { hinge: b.hinge - drop, ..b });
    let (hub, radius, tread) = hub(stand, part);
    let hub = (hub - drop, radius, tread);
    let (x, end) = (part.place().0, -part.place().1.signum());
    let bike = Bike::new(kind);
    // The nearer side first, but there may be a wall.
    let both = |out: f32, z: f32| vec![Site::new(Vec3::new(out, 0.0, z), -Vec3::X), Site::new(Vec3::new(-out, 0.0, z), Vec3::X)];
    let sites = match part {
        _ if let Some(b) = &bike => match part {
            Part::Engine => both(b.bench.engine.x + 0.40, b.bench.engine.z),
            Part::Drivetrain => both(b.bench.chain.x + 0.40, b.bench.chain.z),
            Part::Steering => vec![Site::new(Vec3::Z * b.bench.ahead, Vec3::Z)],
            Part::Left | Part::Right => vec![Site::new(Vec3::new(x * (b.bench.side.x + 0.46), 0.0, b.bench.side.z), Vec3::X * -x)],
            Part::Nose | Part::Tail => vec![Site::new(Vec3::Z * end * (half_length + 0.40), Vec3::Z * -end)],
            _ => both(hub.2 * 0.5 + 0.46, hub.0.z + end * 0.10),
        },
        _ if part.is_tire() => vec![Site::new(Vec3::new(x * (hub.0.x.abs() + hub.2 * 0.5 + 0.44), 0.0, hub.0.z), Vec3::X * -x)],
        Part::Left | Part::Right => vec![Site::new(Vec3::new(x * (girth + 0.46), 0.0, 0.0), Vec3::X * -x)],
        Part::Engine | Part::Steering => {
            let across = here.x.clamp(-0.35, 0.35).min(half_width - 0.3);
            let mut all = vec![Site::new(Vec3::new(across, 0.0, -half_length - 0.27), Vec3::Z)];
            if let Some(b) = &bay {
                // Nobody reaches a bonnet over a long nose, and behind the front wheels there is room beside it.
                let long = b.hinge.z + b.lip.z > 0.9 - half_length;
                if long {
                    all.clear();
                }
                let z = b.hinge.z + b.lip.z * if long { 0.38 } else { 0.52 };
                all.extend([-1.0, 1.0].map(|side| Site::new(Vec3::new(side * (girth + 0.27), 0.0, z), Vec3::X * -side)));
            }
            all
        }
        _ => vec![Site::new(Vec3::new(here.x.clamp(-0.3, 0.3), 0.0, end * (half_length + 0.46)), Vec3::Z * -end)],
    };
    // Not through a wall or into another car. Whoever has no room works from where they are.
    let free = |at: Vec3| {
        let (x, s) = beside(b, at);
        w.road.keep_in(x, s, 0.3) == x && !taken(w, vehicle, x, s)
    };
    let nearest = sites.iter().filter(|site| free(site.at)).min_by(|p, q| p.at.distance(here).total_cmp(&q.at.distance(here)));
    let site = nearest.copied().unwrap_or_else(|| {
        let (px, pz) = part.place();
        Site::new(here, Vec3::new(px * half_width, 0.0, -pz * half_length) * 0.9 - here)
    });
    let behind = (1..=6).map(|i| i as f32 / 6.0).take_while(|far| free(site.at - site.to * 3.0 * *far)).last();
    // Nothing hangs off a bike, so it only gets the hammer.
    let step = if bike.is_some() && part.is_panel() { damage.step(part).min(1) } else { damage.step(part) };
    // Close enough, like the hood.
    let piece = if part.is_panel() { over_road(places(wear::hanging(sort, stand.kind, part), sort, stand.kind, part, step), stand) } else { default() };
    let flank = sort.flank(part).map(|at| at - drop);
    Plan { part, step, site, flank, size, girth, drop: stand.drop(), hub, bay, bike, piece, hole, room: behind.unwrap_or(0.05) }
}

impl Order {
    /// Takes a car to pieces, and says where some of them are.
    fn make(self) -> Kit<Shape> {
        let (kind, part) = (self.stand.kind.car(), self.part);
        let mut whole = self.stand.shape(self.door.is_some());
        let mut damage = self.damage;
        let mut things = Vec::new();
        if part.is_tire() {
            let (at, r, width) = hub(&self.stand, part);
            // One that leans takes up more room.
            let lean = self.stand.sits().lean[usize::from(at.z > 0.0)];
            let side = at.x.signum();
            // The fork is so close to the wheel of a bike that only its own faces will do, and so is the fender of a low car.
            let turning = if kind.is_bike() { garage::turning(kind) } else if self.stand.sits() == default() { Vec::new() } else { self.stand.wheels() };
            let own: Vec<Facet> = turning.iter().filter(|(hub, _)| *hub == at).flat_map(|(_, wheel)| wheel.faces().collect::<Vec<_>>()).collect();
            let is_own = |f: &Facet| own.iter().any(|g| (0..3).all(|k| (g.at[k] + at).distance_squared(f.at[k]) < 1e-7));
            let within = |p: &Vec3| (p.y - at.y).hypot(p.z - at.z) < r * (1.02 + lean * 0.4) && (p.x - at.x) * side > -width * 0.62 && (p.x - at.x) * side < width * 0.75;
            let mut wheel = Shape::new();
            whole.take(|f| f.at.iter().all(within) && (own.is_empty() || is_own(f))).iter().for_each(|f| wheel.put(f));
            let mut from_the_middle = Shape::new();
            from_the_middle.add(&wheel, Transform::from_translation(-at));
            things.push((Thing::Worn, from_the_middle.clone()));
            things.push((Thing::Spare, from_the_middle));
            damage.set(part, 0);
        }
        let open = |m: Shape| match self.door.and_then(|(side, _)| Some((doors::door(self.stand.cabin())?, side))) {
            Some((door, side)) => doors::cut(&m, &door, side, &Shape::new()).rest,
            None => m,
        };
        let loose = !kind.is_bike() && self.damage.step(part) >= 2;
        let stages = acts::stages(part, if loose { 2 } else { damage.step(part).min(1) }).into_iter().map(|left| {
            let mut damage = damage;
            if left.is_some() {
                damage.set(part, 30);
            }
            let bent = wear::eased(&whole, self.stand.kind, &damage, true, left.map(|l| (part, l)));
            let mut m = open(bent);
            // The one that is put back is on its own.
            let mut hangs = damage;
            if part.is_panel() {
                hangs.set(part, 0);
            }
            wear::hang_all(&mut m, &whole, self.stand.kind, &hangs);
            m
        });
        let mut stages: Vec<Shape> = stages.collect();
        let mut piece = None;
        if part.is_panel() && loose {
            let (shape, hangs) = wear::loose(&whole, self.stand.kind, part);
            things.push((Thing::Piece, shape));
            piece = Some(places(hangs, self.stand.cabin().into(), self.stand.kind, part, self.damage.step(part)));
        }
        let hooded = matches!(part, Part::Engine | Part::Steering) && self.stand.club.is_none();
        let hood = if hooded { doors::hood(&stages[0], kind) } else { None };
        let mut bay = None;
        let hood = hood.map(|h| {
            bay = Some(Bay { hinge: h.hinge, lip: h.lip, wide: doors::bonnet(kind).map_or(0.6, |b| b.1) });
            stages[0] = h.rest;
            (h.lid, h.bay)
        });
        Kit { stages, hood, things, bay, piece }
    }
}

/// Where a loose panel is and where it goes. One that is lost lies in front of them.
fn places(hangs: Transform, sort: Sort, kind: sim::Kind, part: Part, step: u8) -> (Transform, Transform) {
    if let Some((home, lies)) = wear::home(sort, part) {
        return (if step >= 3 { lies } else { hangs }, home);
    }
    let size = kind.size();
    let mut to = Transform::from_translation(hangs.translation);
    let (x, end) = (part.place().0, -part.place().1.signum());
    if x == 0.0 {
        to.translation.y = (size.1 * 0.3).clamp(0.36, 0.66);
    }
    let mut from = hangs;
    if step >= 3 {
        from = to;
        if x == 0.0 {
            from.translation = Vec3::new(0.0, 0.10, end * (size.2 + 0.17));
            from.rotation = Quat::from_rotation_y(0.09);
        } else {
            from.translation += Vec3::new(x * 0.16, -0.18, 0.0);
            from.rotation = Quat::from_rotation_z(x * 0.20);
        }
    }
    (from, to)
}

/// The same as seen from the road under the car. What lies there already stays there.
fn over_road((mut from, mut to): (Transform, Transform), stand: &Stand) -> (Transform, Transform) {
    from.translation.y = (from.translation.y - stand.drop()).max(from.translation.y.min(0.10));
    to.translation.y -= stand.drop();
    (from, to)
}

fn order(kits: &mut Vec<(Order, Work)>, it: Order) {
    if kits.iter().any(|(of, _)| *of == it) {
        return;
    }
    if kits.len() >= KEPT {
        kits.remove(0);
    }
    let work = crate::exact::aside(async move {
        let Kit { stages, hood, things, bay, piece } = it.make();
        Kit {
            stages: stages.iter().map(Shape::build).collect(),
            hood: hood.map(|(lid, bay)| (lid.build(), bay.build())),
            things: things.iter().map(|(thing, shape)| (*thing, shape.build())).collect(),
            bay,
            piece,
        }
    });
    kits.push((it, Work::Busy(work)));
}

fn walk_time(plan: &Plan, from: &Transform) -> f32 {
    (plan.site.at.xz().distance(from.translation.xz()) / 4.6).clamp(0.10, 0.40)
}

/// On the way to where the work is: around the car, not through it.
fn way(job: &Job, size: Vec3, t: f32) -> (Pose, Transform) {
    let to = &job.plan.site;
    let share = ease(0.0, job.walks, t);
    let mut at = job.from.translation.lerp(to.at, share).with_y(0.0);
    let over = Vec2::new(size.x + 0.30 - at.x.abs(), size.z + 0.27 - at.z.abs());
    if over.x > 0.0 && over.y > 0.0 {
        // Less and less, as some places are closer to it than that.
        let over = over * ((1.0 - share) * 4.0).min(1.0);
        if over.x < over.y { at.x += over.x * at.x.signum() } else { at.z += over.y * at.z.signum() }
    }
    let far = job.from.translation.xz().distance(to.at.xz());
    let speed = far / job.walks.max(0.05) * f32::from(share < 1.0);
    let walker = Walker { vs: speed, ..Walker::at(0.0, 0.0, 0.0) };
    let (pose, _) = walk::pose(&walker, &job.frame, share * far / walk::step_length(speed) * std::f32::consts::PI, t, false);
    let faces = Quat::from_rotation_y(to.yaw());
    (pose, Transform::from_translation(at).with_rotation(job.from.rotation.slerp(faces, ease(0.0, job.walks * 0.9, t))))
}

/// Notices who repairs what, and moves them on.
fn follow(
    game: Res<Game>,
    session: Res<Session>,
    settings: Res<crate::settings::Settings>,
    time: Res<Time<Real>>,
    look: Res<Look>,
    doors: Res<Doors>,
    mut repairs: ResMut<Repairs>,
    mut before: Local<f32>,
) {
    let w = &game.world;
    let repairs = &mut *repairs;
    let filmed = game.film.is_rolling();
    if w.time < *before || w.phase != Phase::Playing {
        repairs.jobs.clear();
    }
    let since = (w.time - *before).max(0.0);
    *before = w.time;
    let dt = if game.paused { 0.0 } else { (if filmed { since } else { time.delta_secs() }).min(0.05) };
    repairs.dt = dt;
    let jobs = &repairs.jobs;
    repairs.held.retain(|vehicle, share| {
        // Not without somebody's hands on it.
        if !jobs.values().any(|j| j.vehicle == *vehicle) {
            *share -= dt / FALLS;
        }
        *share > 0.0
    });
    if w.phase != Phase::Playing {
        return;
    }
    let online = session.status == Status::Playing;
    let someone = w.foot.is_some() || online && session.remotes.iter().any(|r| r.foot.is_some());
    if !someone {
        repairs.jobs.clear();
        return;
    }
    let remotes = session.remotes.iter().filter(|_| online);
    let mut people = Vec::new();
    if let Some(walker) = w.foot.filter(|_| w.life == Life::Alive) {
        people.push((Key::Me, walker, w.ride));
    }
    people.extend(remotes.filter(|r| r.life == Life::Alive).filter_map(|r| Some((Key::Player(r.id), r.foot?, r.ride))));
    repairs.jobs.retain(|key, _| people.iter().any(|p| p.0 == *key));
    for (key, walker, ride) in people {
        let me = key == Key::Me;
        let old = repairs.jobs.get(&key);
        // Whoever turns a car over repairs nothing meanwhile.
        if w.to_heave(&walker).is_some() {
            repairs.jobs.remove(&key);
            continue;
        }
        let idle = old.is_none() && !walker.fixing;
        if idle && !(me && !w.car.damage.is_whole()) {
            continue;
        }
        let known = w.loose_at(ride as usize).and_then(|l| Some((l.body, l.empty?.damage)));
        let Some((b, damage)) = known.filter(|k| (k.0.s - w.car.s).abs() < FAR || me).filter(|_| walker.act == Act::Free && walker.y - w.ground(walker.x, walker.s) < 0.2) else {
            repairs.jobs.remove(&key);
            continue;
        };
        let damage = if me { w.car.damage } else { damage };
        // Taken to pieces before they touch it.
        if let Some(part) = w.work_at_hand().filter(|_| me && idle) {
            if let Some(stand) = Stand::of(w, &look, ride) {
                order(&mut repairs.kits, Order { stand, part, damage, door: doors.cut(ride) });
            }
            continue;
        }
        if idle {
            continue;
        }
        let current = old.filter(|j| j.vehicle == ride && j.proud.is_none()).map(|j| j.plan.part);
        let fixed = current.is_some_and(|p| damage.step(p) == 0);
        let part = if !walker.fixing {
            None
        } else if me {
            // It says nothing for the one step in which it is done.
            w.mending.or(current.filter(|_| !fixed))
        } else {
            current.filter(|_| !fixed).or_else(|| guess(&damage, &b, &walker))
        };
        if part.is_none() || part != current {
            // Done with the last one, or something came up.
            let finished = fixed && old.is_some_and(|j| j.shown > 0.5);
            if part.is_none() {
                let Some(job) = repairs.jobs.get_mut(&key) else { continue };
                if finished {
                    (job.proud, job.shown) = (Some(0.0), 1.0);
                }
                let stays = walker.pace() < 0.5 && job.vehicle == ride;
                match &mut job.proud {
                    Some(t) if *t < LASTS && stays => {
                        *t += dt;
                        job.now = job.plan.after(&job.frame, *t);
                        job.things.clear();
                    }
                    _ => _ = repairs.jobs.remove(&key),
                }
                continue;
            }
        }
        let Some(part) = part else { continue };
        if part != current.unwrap_or(part) || current.is_none() {
            let Some(stand) = Stand::of(w, &look, ride) else { continue };
            let who = if me {
                crate::getaway::dressed(w, w.me, settings.worn(w.own_kind()).driver)
            } else {
                let players = session.room.iter().flat_map(|room| &room.players);
                players.into_iter().find(|p| Key::Player(p.id) == key).map_or(default(), |p| crate::getaway::dressed(w, p.id, p.driver))
            };
            let frame = parts::frame(&who);
            // From where they were drawn, which is not always where the rules have them.
            let from = old.filter(|j| j.vehicle == ride).map(|j| {
                let up = frame.thigh + frame.shin;
                let hips = j.now.1.transform_point(Vec3::Y * up);
                Transform::from_translation(hips.with_y(0.0)).with_rotation(Quat::from_rotation_y(j.plan.site.yaw()))
            });
            let from = from.unwrap_or_else(|| {
                Transform::from_translation(local(&b, walker.x, walker.s)).with_rotation(Quat::from_rotation_y(b.yaw - walker.yaw))
            });
            let hole = doors.cut(ride).is_some_and(|(side, lost)| lost && side == part.place().0);
            let plan = plan(w, ride, &b, &damage, part, from.translation, &stand, hole);
            let takes = part.fix_seconds(damage.level(part));
            let side = if plan.site.at.x.abs() > 0.1 { plan.site.at.x } else { from.translation.x }.signum();
            let lift = swing::path(w, ride, &who, side, None).filter(|p| p.lies != 0.0).map(|p| (p, from, LIFTS.min(takes * 0.35)));
            let done = if me { w.fixing } else { 0.0 };
            let job = Job {
                vehicle: ride,
                plan,
                frame,
                from,
                since: 0.0,
                lift,
                walks: walk_time(&plan, &from),
                takes,
                done,
                began: done,
                shown: 0.0,
                cues: plan.cues(),
                proud: None,
                click: 0.0,
                now: (default(), from),
                things: Vec::new(),
            };
            repairs.jobs.insert(key, job);
        }
        let Some(job) = repairs.jobs.get_mut(&key) else { continue };
        job.since += dt;
        job.done = if me { w.fixing } else { (job.since / job.takes).min(0.97) };
        let late = job.lift.as_ref().map_or(0.0, |l| l.2);
        let since = job.since - late;
        if let Some((path, from, long)) = job.lift.as_ref().filter(|_| since < 0.0) {
            let t = job.since / long * 0.36;
            let (pose, place) = path.raises(t);
            let near = ease(0.0, 0.08, t);
            let mut now = (Pose::default().blend(&pose, near), place);
            now.1.translation = from.translation.lerp(place.translation, near);
            now.1.rotation = from.rotation.slerp(place.rotation, near);
            job.now = now;
            // From there on to the work.
            let hips = place.transform_point(Vec3::Y * (job.frame.thigh + job.frame.shin));
            job.from = Transform::from_translation(hips.with_y(0.0)).with_rotation(place.rotation);
            job.walks = walk_time(&job.plan, &job.from);
        }
        if job.lift.is_some() {
            let share = if since < 0.0 { picked_up(job.since / late * 0.36) } else { 1.0 };
            let held = repairs.held.entry(ride).or_default();
            *held = held.max(share);
        }
        // The first moment goes by on the way there, unless they carry on with something.
        let gone = (late + job.walks * 0.8) / job.takes;
        let q = if job.began > gone { job.done } else { ((job.done - gone) / (1.0 - gone)).max(0.0) };
        job.shown = q;
        let show = job.plan.show(&job.frame, q, job.since);
        let at_it = ease(job.walks * 0.55, job.walks + 0.06, since);
        let mut body = if since < 0.0 { job.now } else { show.body };
        if at_it < 1.0 && since >= 0.0 {
            let (pose, place) = way(job, job.plan.size.with_x(job.plan.girth), since);
            body = (pose.blend(&body.0, at_it), Transform {
                translation: place.translation.lerp(body.1.translation, at_it),
                rotation: place.rotation.slerp(body.1.rotation, at_it),
                scale: Vec3::ONE,
            });
        }
        job.now = body;
        job.things = show.things;
        for (thing, place) in &mut job.things {
            if !matches!(thing, Thing::Piece | Thing::Worn) {
                place.scale *= at_it;
            }
        }
        if let Some(bench) = repairs.benches.get_mut(&ride).filter(|b| b.order.part == part) {
            (bench.stage, bench.lid_share, bench.tilt, bench.left) = (show.stage, show.lid, show.tilt, 1.0);
            // Where the hood really is, now that it is known.
            if let (Some(real), Some(guessed)) = (bench.bay, &mut job.plan.bay) {
                *guessed = Bay { hinge: real.hinge - Vec3::Y * bench.order.stand.drop(), ..real };
            }
            job.plan.piece = bench.piece.map_or(job.plan.piece, |p| over_road(p, &bench.order.stand));
        }
    }
}

/// Swaps a car in pieces in for as long as somebody works on it, and has all of it make noise and dust.
fn dress(
    mut commands: Commands,
    game: Res<Game>,
    look: Res<Look>,
    (doors, lows): (Res<Doors>, Res<Lows>),
    mut repairs: ResMut<Repairs>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut puffs: ResMut<Puffs>,
    mut play: MessageWriter<Play>,
    mut hosts: Query<(Entity, &TrafficBody, &mut Transform)>,
    mut parts: Query<(&mut Transform, &mut Mesh3d), Without<TrafficBody>>,
    mut heard: Local<HashMap<Key, (f32, f32)>>,
) {
    let repairs = &mut *repairs;
    if repairs.jobs.is_empty() && repairs.benches.is_empty() && repairs.held.is_empty() {
        if !repairs.cars.is_empty() {
            repairs.cars.clear();
        }
        heard.clear();
        return;
    }
    let (w, dt) = (&game.world, repairs.dt);
    let Repairs { jobs, benches, kits, tools, cars, held, noise, .. } = repairs;
    for (_, work) in kits.iter_mut() {
        if let Work::Busy(task) = work && let Some(kit) = block_on(poll_once(task)) {
            let mut add = |mesh: Mesh| meshes.add(mesh);
            *work = Work::Done(Kit {
                stages: kit.stages.into_iter().map(&mut add).collect(),
                hood: kit.hood.map(|(lid, bay)| (add(lid), add(bay))),
                things: kit.things.into_iter().map(|(thing, mesh)| (thing, add(mesh))).collect(),
                bay: kit.bay,
                piece: kit.piece,
            });
        }
    }
    let wanted = |v: u32| jobs.values().any(|j| j.vehicle == v) || benches.contains_key(&v) || held.contains_key(&v);
    cars.clear();
    let mut on: HashMap<u32, Entity> = HashMap::new();
    for (entity, body, mut place) in &mut hosts {
        let vehicle = body.0 as u32;
        if wanted(vehicle) && !w.is_absent(body.0) {
            let lies = w.loose_at(body.0).filter(|l| w.is_bike(vehicle) && l.roll != 0.0).map(|l| l.roll);
            let car = if let Some(roll) = lies {
                let kind = w.traffic.vehicles[body.0].kind.car();
                let stands = swing::upright(kind, *place);
                let up = held.get(&vehicle).copied().unwrap_or(0.0).max(doors.picked_up(vehicle));
                let roll = roll * (1.0 - up);
                let size = place.scale;
                *place = stands * Transform::from_xyz(0.0, bikes::lifted(kind, roll), 0.0).with_rotation(Quat::from_rotation_z(-roll)).with_scale(size);
                stands
            } else {
                *place
            };
            cars.insert(vehicle, car * down(-lows.of(w, vehicle)));
            on.insert(vehicle, entity);
        }
    }
    // Every car that somebody works on gets a bench.
    for job in jobs.values().filter(|j| j.proud.is_none()) {
        let (Some(&host), Some(stand)) = (on.get(&job.vehicle), Stand::of(w, &look, job.vehicle)) else { continue };
        let part = job.plan.part;
        let damage = if w.ride == job.vehicle { w.car.damage } else { w.loose_at(job.vehicle as usize).and_then(|l| l.empty).map_or(default(), |e| e.damage) };
        // Fixed a moment ago: it stays as it is until they go on.
        if damage.step(part) == 0 {
            continue;
        }
        let want = Order { stand, part, damage, door: doors.cut(job.vehicle) };
        if benches.get(&job.vehicle).is_some_and(|b| b.order == want && b.host == host) {
            continue;
        }
        let Some(kit) = kits.iter().find_map(|(of, work)| if let Work::Done(kit) = work { (*of == want).then_some(kit) } else { None }) else {
            order(kits, want);
            continue;
        };
        if let Some(old) = benches.remove(&job.vehicle) {
            clear(&mut commands, old);
        }
        let mut spawn = |mesh: &Handle<Mesh>, place: Transform| commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(look.ink.clone()), place, ChildOf(host))).id();
        let body = spawn(&kit.stages[0], default());
        let (bay, piece) = (kit.bay, kit.piece);
        let lid = kit.hood.as_ref().zip(bay).map(|((lid, _), bay)| spawn(lid, bay.lid(0.0)));
        let others = kit.hood.iter().map(|(_, room)| spawn(room, default())).collect();
        let things = kit.things.iter().map(|(thing, mesh)| {
            // What was on the car is still there in the first picture.
            let at = job.things.iter().find(|t| t.0 == *thing).map_or(Transform::from_scale(Vec3::ZERO), |t| t.1);
            (*thing, spawn(mesh, at))
        }).collect();
        // Not drawn itself, but what is on it still is.
        commands.entity(host).insert(RenderLayers::none());
        benches.insert(job.vehicle, Bench { host, order: want, stage: 0, body, lid, others, things, lid_share: 0.0, tilt: default(), left: 1.0, bay, piece });
    }
    let mut finished = Vec::new();
    for (&vehicle, bench) in benches.iter_mut() {
        let job = jobs.values().find(|j| j.vehicle == vehicle && j.plan.part == bench.order.part);
        let held = job.is_some_and(|j| j.proud.is_none());
        if !held {
            bench.left -= dt / DROPS;
        }
        if bench.left <= 0.0 || on.get(&vehicle) != Some(&bench.host) {
            finished.push(vehicle);
            continue;
        }
        let left = ease(0.0, 1.0, bench.left);
        // Tipped around a point on the road, seen from a car that may be closer to it.
        let up = down(-lows.of(w, vehicle));
        let tilt = Transform { translation: bench.tilt.translation * left, rotation: Quat::IDENTITY.slerp(bench.tilt.rotation, left), scale: Vec3::ONE };
        let level = up * tilt * down(lows.of(w, vehicle));
        if let Ok((_, _, mut host)) = hosts.get_mut(bench.host) {
            *host = *host * level;
        }
        let kit = kits.iter().find_map(|(of, work)| if let Work::Done(kit) = work { (*of == bench.order).then_some(kit) } else { None });
        if let Ok((_, mut mesh)) = parts.get_mut(bench.body) && let Some(stage) = kit.and_then(|k| k.stages.get(bench.stage)) && mesh.0 != *stage {
            mesh.0 = stage.clone();
        }
        if let (Some(lid), Some(bay)) = (bench.lid, bench.bay) && let Ok((mut place, _)) = parts.get_mut(lid) {
            *place = bay.lid(bench.lid_share * left);
        }
        let empty = Vec::new();
        let shown = job.filter(|_| held).map_or(&empty, |j| &j.things);
        for (thing, _) in shown {
            if bench.things.contains_key(thing) {
                continue;
            }
            let mesh = match tools.get(thing) {
                Some(mesh) => mesh.clone(),
                None => {
                    let Some(shape) = tools::draw(*thing) else { continue };
                    let mesh = meshes.add(shape.build());
                    tools.insert(*thing, mesh.clone());
                    mesh
                }
            };
            let place = Transform::from_scale(Vec3::ZERO);
            bench.things.insert(*thing, commands.spawn((Mesh3d(mesh), MeshMaterial3d(look.ink.clone()), place, ChildOf(bench.host))).id());
        }
        // The tools are where the road is, and not where the car is tipped to.
        let back = Transform::from_matrix(level.to_matrix().inverse()) * up;
        for (thing, entity) in &bench.things {
            let Ok((mut place, _)) = parts.get_mut(*entity) else { continue };
            *place = match (shown.iter().find(|s| s.0 == *thing), thing) {
                (Some((_, at)), _) => back * *at,
                // The wheel that was there is there again.
                (None, Thing::Worn) if !fixed(w, vehicle, bench.order.part) => Transform::from_translation(bench_hub(bench)).with_scale(flat(bench)),
                (None, Thing::Spare) if fixed(w, vehicle, bench.order.part) => Transform::from_translation(bench_hub(bench)),
                _ => Transform::from_scale(place.scale * 0.6),
            };
        }
    }
    for vehicle in finished {
        if let Some(bench) = benches.remove(&vehicle) {
            clear(&mut commands, bench);
        }
    }
    // What is heard and flies about.
    let rng = noise.get_or_insert_with(|| Noise::new(7));
    heard.retain(|key, _| jobs.contains_key(key));
    for (key, job) in jobs.iter_mut() {
        let Some(car) = cars.get(&job.vehicle) else { continue };
        let proud = job.proud.unwrap_or(-1.0);
        // From where it began, when it begins somewhere in the middle.
        let (from, was_proud) = heard.insert(*key, (job.shown, proud)).unwrap_or((job.shown, -1.0));
        let place = |at: Vec3| car.transform_point(at);
        let b = w.vehicle(job.vehicle as usize).unwrap_or(w.car.body());
        let me = w.foot.map_or((w.car.x, w.car.s), |f| (f.x, f.s));
        let away = (b.s - me.1).abs();
        let (side, faint) = if *key == Key::Me { (0.0, 1.0) } else { ((b.x - me.0) / (3.0 + away * 0.3), 1.0 / (1.0 + away / 18.0)) };
        let secret = hidden(&game).is_some_and(|id| *key == Key::Player(id));
        let mut say = |shot: shots::Shot| if !secret { play.write(Play(shot.vary(rng, 0.07).placed(side, faint))); };
        if from < job.shown {
            for (_, cue, at) in job.cues.iter().filter(|c| (from..job.shown).contains(&c.0)) {
                fire(*cue, place(*at), car.rotation * -job.plan.site.to, &mut puffs, &mut say);
            }
        }
        if PATS.iter().any(|at| was_proud < *at && proud >= *at) {
            say(shots::pat());
        }
        let at = place(job.plan.focus());
        job.click -= dt;
        if job.proud.is_none() && job.plan.turns(job.shown) && job.click <= 0.0 && dt > 0.0 {
            job.click = 0.13;
            say(shots::spanner());
            if job.plan.part == Part::Drivetrain {
                sparks(&mut puffs, at, car.rotation * -job.plan.site.to * 1.5, 2);
            }
        }
        // It cools down while they work on it.
        let hot = job.plan.part == Part::Engine && (0.13..0.86).contains(&job.shown);
        if hot && puffs.chance() * 0.5 + 0.5 < dt * 15.0 * (1.0 - job.shown) {
            steam(&mut puffs, at, 0.6);
        }
    }
}

fn fixed(w: &World, vehicle: u32, part: Part) -> bool {
    let known = w.loose_at(vehicle as usize).and_then(|l| l.empty).map(|e| e.damage);
    let damage = if w.ride == vehicle { Some(w.car.damage) } else { known };
    damage.is_none_or(|d| d.step(part) == 0)
}

fn bench_hub(bench: &Bench) -> Vec3 {
    let (at, r, _) = hub(&bench.order.stand, bench.order.part);
    if fixed_size(bench) { at } else { at - Vec3::Y * r * 0.2 }
}

fn fixed_size(bench: &Bench) -> bool {
    bench.order.damage.step(bench.order.part) < 2
}

/// As in `wear::flat`.
fn flat(bench: &Bench) -> Vec3 {
    if fixed_size(bench) { Vec3::ONE } else { Vec3::new(1.25, 0.8, 0.8) }
}

fn clear(commands: &mut Commands, bench: Bench) {
    for entity in bench.others.into_iter().chain(bench.lid).chain(bench.things.into_values()).chain([bench.body]) {
        commands.entity(entity).try_despawn();
    }
    if let Ok(mut host) = commands.get_entity(bench.host) {
        host.try_remove::<RenderLayers>();
    }
}

fn steam(puffs: &mut Puffs, at: Vec3, big: f32) {
    let (way, turn) = (puffs.any_way(), puffs.chance() * std::f32::consts::PI);
    puffs.throw(Puff {
        at: at + way * Vec3::new(0.25, 0.05, 0.2),
        speed: Vec3::Y * 1.7 + way * 0.5,
        rise: 0.5,
        drag: 1.0,
        span: 0.9,
        size: (0.12, 0.62 * big),
        color: 0xF4EDE8,
        solid: 0.72,
        turn,
        ..default()
    });
}

fn dust(puffs: &mut Puffs, at: Vec3, count: usize, big: f32) {
    for _ in 0..count {
        let (way, turn) = (puffs.any_way(), puffs.chance() * std::f32::consts::PI);
        puffs.throw(Puff {
            at: at + way * Vec3::new(0.15, 0.03, 0.15) + Vec3::Y * 0.05,
            speed: way * Vec3::new(1.4, 0.2, 1.4) + Vec3::Y * 0.5,
            drag: 2.5,
            span: 0.5,
            size: (0.06, 0.30 * big),
            color: 0xD9C3B0,
            solid: 0.6,
            turn,
            ..default()
        });
    }
}

fn sparks(puffs: &mut Puffs, at: Vec3, on: Vec3, count: usize) {
    for _ in 0..count {
        let (way, turn) = (puffs.any_way(), puffs.chance() * std::f32::consts::PI);
        puffs.throw(Puff {
            kind: Puffed::Spark,
            at,
            speed: on + way * 2.4 + Vec3::Y * 1.6,
            rise: -9.0,
            span: 0.34,
            size: (0.085, 0.02),
            color: 0xFFC24A,
            solid: 0.95,
            turn,
            ..default()
        });
    }
}

/// `out` is the way from the car to whoever works on it.
fn fire(cue: Cue, at: Vec3, out: Vec3, puffs: &mut Puffs, say: &mut impl FnMut(shots::Shot)) {
    match cue {
        Cue::Open => say(shots::car_door(false, 1.5)),
        Cue::Steam => {
            say(shots::hiss());
            (0..9).for_each(|_| steam(puffs, at, 1.0));
        }
        Cue::Hit => {
            say(shots::hammer());
            sparks(puffs, at + out * 0.05, out * 1.2, 9);
        }
        Cue::Pump => say(shots::pump()),
        Cue::Toss => say(shots::thrown(3.0)),
        Cue::Bounce => {
            say(shots::bounce(false));
            dust(puffs, at, 4, 1.0);
        }
        Cue::Clonk => {
            say(shots::hammer().vary(&mut Noise::new(3), 0.3));
            dust(puffs, at + out * 0.1, 4, 0.8);
        }
        Cue::Drop => {
            say(shots::bounce(true));
            dust(puffs, at, 7, 1.3);
        }
        Cue::Pop => {
            say(shots::pop());
            dust(puffs, at + out * 0.1, 3, 0.7);
            for _ in 0..4 {
                let way = puffs.any_way();
                puffs.throw(Puff { kind: Puffed::Glint, at: at + out * 0.12 + way * 0.22, span: 0.4, size: (0.0, 0.16), color: 0xFFF3CF, solid: 1.0, ..default() });
            }
        }
        Cue::Slam => {
            say(shots::car_door(true, 1.8));
            dust(puffs, at + Vec3::Y * 0.1, 6, 1.0);
        }
        Cue::Roll => say(shots::trundle()),
        Cue::Pat => say(shots::pat()),
    }
}
