//! Which doors move right now, and by whose hand. Everything follows from what players do on foot, which
//! others are told anyway, so nobody has to say a word about doors.

use std::collections::HashMap;

use bevy::{
    prelude::*,
    tasks::{Task, block_on, poll_once},
};
use sim::{Act, Body, CarKind, Damage, Event, Kind, Life, Part, Phase, Walker, World};

use super::{Door, cut, entry::{self, Path, What}, footwell};
use crate::{
    Game,
    bikes,
    cabins::Cabin,
    art::Shape,
    audio::{GameEvent, Play, hushed, shots},
    clips::Cast,
    foot::Key,
    legends::drivers::Star,
    net::{Session, Status, view::{self, Ghost}},
    people::{Character, rig::Pose, seat},
    rides,
    rough::crew,
    scene::{Draw, Look, PlayerCar, TrafficBody},
    settings::Settings,
    shop::Wear,
    trim, wear,
    tuning::{self, Lows},
};

/// Doors and those who go through them are where they should be.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Swung;

pub fn plugin(app: &mut App) {
    app.init_resource::<Doors>()
        .add_systems(Update, (follow, hang, take_along).chain().in_set(Swung).in_set(Cast).after(Draw).after(view::Remotes).before(crate::foot::Figures));
}

/// Seconds in which a door shuts that nobody holds.
const SLAM: f32 = 0.18;
/// Seconds that one stays open after somebody jumped out at speed.
const FLUNG: f32 = 0.45;
/// Meters from the player at which the car they left gets its closed look back, so that nobody sees the
/// seats go.
const LEFT: f32 = 14.0;
/// Finished cuts that are kept, for the next time.
const KEPT: usize = 6;

/// Somebody on the way in or out.
struct Move {
    vehicle: u32,
    what: What,
    side: f32,
    /// On the clock of `entry`.
    t: f32,
    /// They sit and drive, but the door is still open.
    sat: bool,
    path: Path,
}

/// An open door.
struct Swing {
    side: f32,
    share: f32,
    /// Seconds for which it stays open by itself.
    flung: f32,
    held: bool,
    rig: Option<Rig>,
}

/// What is drawn for it, on whichever entity stands for the car right now.
struct Rig {
    want: Want,
    on: Entity,
    /// The mesh of the car as it was, and the one with a hole in it.
    closed: Handle<Mesh>,
    open: Handle<Mesh>,
    leaves: Vec<Entity>,
    hinge: f32,
    others: Vec<Entity>,
    hidden: Vec<Entity>,
}

/// What a cut is made from.
#[derive(Clone, Copy, PartialEq)]
struct Want {
    vehicle: u32,
    left: bool,
    /// Another player may be in it, which is drawn a little differently.
    remote: bool,
    looks: u16,
    wear: Wear,
    color: u32,
    kind: Kind,
}

struct Made<T> {
    /// With and without its wheels: as it stands on the road, and as somebody drives it.
    standing: T,
    driven: T,
    leaves: Vec<T>,
    frame: T,
    /// The legends on the road bring their own.
    inside: Option<T>,
    hinge: f32,
}

enum Work {
    Busy(Task<Made<Mesh>>),
    Done(Made<Handle<Mesh>>),
}

#[derive(Resource, Default)]
pub struct Doors {
    moves: HashMap<Key, Move>,
    swings: HashMap<u32, Swing>,
    works: Vec<(Want, Work)>,
    /// Where the cars are drawn that somebody is busy with.
    cars: HashMap<u32, Transform>,
    /// Who sat in a car at the last look.
    seated: Vec<Key>,
    /// Cars whose drivers have just lost them, and how long ago.
    evicted: Vec<(u32, f32)>,
    /// And how much lower they are than others.
    lows: HashMap<u32, f32>,
    /// How long this picture lasts.
    dt: f32,
}

impl Doors {
    /// Whether somebody is on the way into this vehicle or out of it.
    pub fn in_use(&self, vehicle: u32) -> bool {
        self.moves.values().any(|m| m.vehicle == vehicle)
    }

    /// Where somebody is who is on the way in or out: their limbs, and their place in the world.
    pub fn pose(&self, key: Key) -> Option<(Pose, Transform)> {
        let it = self.moves.get(&key).filter(|m| !m.sat)?;
        let (pose, place) = it.path.pose(it.what, it.t);
        // A car may be lower than others, but the road beside it isn't.
        let wide = it.path.kind.spec().half_width;
        let out = ((place.translation.x.abs() - wide + 0.25) / 0.4).clamp(0.0, 1.0);
        Some((pose, self.beside(it)? * tuning::down(-out * self.lows.get(&it.vehicle).copied().unwrap_or(0.0)) * place))
    }

    /// Where the player's own eyes are while they get in or out, for those who drive from the seat, and how
    /// much of the view that is.
    pub fn eyes(&self) -> Option<(Transform, f32)> {
        let it = self.moves.get(&Key::Me).filter(|m| !m.sat)?;
        let (eyes, share) = it.path.eyes(it.what, it.t);
        Some((self.beside(it)? * eyes, share))
    }

    /// The space that somebody moves in who gets in or out: that of the car, but a bike may lie on its side.
    fn beside(&self, it: &Move) -> Option<Transform> {
        let car = *self.cars.get(&it.vehicle)?;
        Some(if it.path.kind.is_bike() { upright(it.path.kind, car) } else { car })
    }

    /// How far whoever gets on this bike has picked it up.
    pub fn picked_up(&self, vehicle: u32) -> f32 {
        let hands = self.moves.values().filter(|m| m.vehicle == vehicle && m.what != What::Out && m.path.kind.is_bike());
        hands.map(|m| entry::picked_up(m.t)).fold(0.0, f32::max)
    }

    /// Whoever steals this car: the seconds on their clock, and on which side they are.
    pub fn thief(&self, vehicle: u32) -> Option<(f32, f32)> {
        self.moves.values().find(|m| m.vehicle == vehicle && m.what == What::Steal).map(|m| (m.t, m.side))
    }

    /// The side on which a car is drawn with a door that can open, even if that is shut, and whether that
    /// door is missing.
    pub fn cut(&self, vehicle: u32) -> Option<(f32, bool)> {
        let it = self.swings.get(&vehicle)?;
        it.rig.as_ref().map(|r| (it.side, r.leaves.is_empty()))
    }

    pub fn car(&self, vehicle: u32) -> Option<Transform> {
        self.cars.get(&vehicle).copied()
    }

    /// The door that whoever has just sat down in this car pulls shut: its side, and how far open it is.
    pub fn closing(&self, vehicle: u32) -> Option<(f32, f32)> {
        let it = self.swings.get(&vehicle)?;
        let pulled = self.moves.values().any(|m| m.vehicle == vehicle && m.sat);
        (pulled && it.share > 0.0 && it.rig.as_ref().is_some_and(|r| !r.leaves.is_empty())).then_some((it.side, it.share))
    }
}

/// A bike as if it stood on its wheels where it is.
pub fn upright(kind: CarKind, bike: Transform) -> Transform {
    // It lies on the road at some height, and its wheels are down there.
    let ahead = bike.forward();
    let up = Vec3::Y.reject_from_normalized(*ahead).normalize_or(Vec3::Y);
    let over = bike.up().angle_between(up);
    Transform::from_translation(bike.translation - Vec3::Y * bikes::lifted(kind, over)).looking_to(ahead, up)
}

/// The way through a car's door for one person.
pub fn path(w: &World, vehicle: u32, who: &Character, side: f32, hinge: Option<f32>) -> Option<Path> {
    let kind = w.traffic.vehicles.get(vehicle as usize)?.kind.car();
    let cabin = Cabin::at(w, vehicle, kind);
    let mut path = Path::new(cabin.kind, who, super::door(cabin), hinge.unwrap_or(kind.spec().half_width - 0.05), side, cabin.frame());
    let lies = w.loose_at(vehicle as usize).filter(|_| kind.is_bike()).map_or(0.0, |l| l.roll);
    path.lies = if lies.abs() > 0.3 { lies } else { 0.0 };
    Some(path)
}

/// The side whose door somebody uses, as in `sim::foot`.
fn nearer(w: &World, vehicle: u32, b: &Body, walker: &Walker) -> f32 {
    let kind = w.traffic.vehicles[vehicle as usize].kind;
    let cost = |side: f32| {
        let (x, s) = sim::door(kind, b, side);
        (x - walker.x).hypot(s - walker.s) + if w.road.keep_in(x, s, 0.35) != x { 20.0 } else { 0.0 }
    };
    if cost(-1.0) < cost(1.0) { -1.0 } else { 1.0 }
}

/// Notices who gets in or out, and moves their clocks on.
fn follow(
    game: Res<Game>,
    session: Res<Session>,
    settings: Res<Settings>,
    time: Res<Time<Real>>,
    mut events: MessageReader<GameEvent>,
    mut doors: ResMut<Doors>,
    mut before: Local<f32>,
) {
    let w = &game.world;
    let doors = &mut *doors;
    // A replay runs on the clock of the film, which is slower and jumps.
    let filmed = game.film.is_rolling();
    if w.time < *before || w.phase != Phase::Playing {
        doors.moves.clear();
        doors.seated.clear();
        doors.swings.values_mut().for_each(|s| (s.share, s.held, s.flung) = (0.0, false, 0.0));
    }
    let since = (w.time - *before).max(0.0);
    *before = w.time;
    let dt = if game.paused { 0.0 } else { (if filmed { since } else { time.delta_secs() }).min(0.05) };
    doors.dt = dt;
    doors.evicted.retain_mut(|(_, age)| {
        *age += dt;
        *age < 1.6
    });
    doors.evicted.extend(events.read().filter_map(|e| if let Event::Evicted(v) = e.0 { Some((v, 0.0)) } else { None }));
    if w.phase != Phase::Playing {
        return;
    }
    let mut people = vec![(Key::Me, w.foot, w.ride, w.me, crate::getaway::dressed(w, w.me, settings.worn(w.own_kind()).driver), w.life)];
    if session.status == Status::Playing {
        people.extend(session.remotes.iter().map(|r| {
            let players = session.room.iter().flat_map(|room| &room.players);
            let who = crate::getaway::dressed(w, r.id, players.into_iter().find(|p| p.id == r.id).map_or(default(), |p| p.driver));
            (Key::Player(r.id), r.foot, r.ride, r.slot, who, r.life)
        }));
    }
    doors.moves.retain(|key, _| people.iter().any(|p| p.0 == *key));
    let mut sat_now = Vec::new();
    for (key, foot, ride, slot, who, life) in people {
        let sat_before = doors.seated.contains(&key);
        let Some(walker) = foot.filter(|_| life == Life::Alive) else {
            if life != Life::Alive {
                doors.moves.remove(&key);
                continue;
            }
            sat_now.push(key);
            // In, and off they go with the door still open.
            let done = doors.moves.get_mut(&key).is_none_or(|m| {
                if !m.sat {
                    let ends = if m.what == What::Steal { entry::STEAL } else { entry::IN };
                    (m.sat, m.t) = (true, m.t.max(ends - 0.03));
                }
                m.t += dt;
                m.what == What::Out || m.vehicle != ride || entry::door(m.what, m.t) <= 0.0
            });
            if done {
                doors.moves.remove(&key);
            }
            continue;
        };
        let robbed = |v: u32| w.has_driver(v) || doors.evicted.iter().any(|e| e.0 == v);
        let current = doors.moves.get(&key).map(|m| (m.vehicle, m.what));
        let start = match walker.act {
            Act::Leaving(t) if current != Some((ride, What::Out)) => Some((ride, What::Out, t)),
            Act::Entering(v, t) if current.is_none_or(|(of, what)| of != v || what == What::Out) => {
                Some((v, if walker.robbing || robbed(v) { What::Steal } else { What::In }, t))
            }
            // The word that somebody was in it came a little later.
            Act::Entering(v, t) if current == Some((v, What::In)) && t < 0.5 && robbed(v) => Some((v, What::Steal, t)),
            _ => None,
        };
        if let Some((vehicle, what, t)) = start {
            let Some(b) = w.vehicle(vehicle as usize) else { continue };
            let side = if what == What::Out {
                let ((sin, cos), dx, ds) = (b.yaw.sin_cos(), walker.x - b.x, walker.s - b.s);
                if dx * cos - ds * sin < 0.0 { -1.0 } else { 1.0 }
            } else {
                nearer(w, vehicle, &b, &walker)
            };
            if what == What::Out && w.is_overturned(vehicle) {
                // Nobody steps out of that as usual: the door flies open, and they crawl.
                let swing = Swing { side, share: 0.0, flung: FLUNG, held: false, rig: None };
                doors.swings.entry(vehicle).or_insert(swing).flung = FLUNG;
                continue;
            }
            let t = doors.moves.get(&key).filter(|m| m.vehicle == vehicle && what == What::Steal && m.what == What::In).map_or(t.min(entry::HOLD), |m| m.t);
            let hinge = doors.works.iter().find_map(|(want, work)| match work {
                Work::Done(made) if want.vehicle == vehicle => Some(made.hinge),
                _ => None,
            });
            if let Some(path) = path(w, vehicle, &who, side, hinge) {
                doors.moves.insert(key, Move { vehicle, what, side, t, sat: false, path });
            }
        } else if matches!(walker.act, Act::Tumbling(_)) && sat_before {
            // Out head first, and the door flaps behind them.
            if let Some(b) = w.vehicle(ride as usize) {
                let side = if walker.x < b.x { -1.0 } else { 1.0 };
                let swing = Swing { side, share: 0.0, flung: FLUNG, held: false, rig: None };
                let old = doors.swings.entry(ride).or_insert(swing);
                old.flung = FLUNG;
            }
        }
        let Some(m) = doors.moves.get_mut(&key) else { continue };
        let stays = match (m.what, walker.act) {
            (What::Out, Act::Leaving(_)) => true,
            // They have other plans, and the door shuts by itself.
            (What::Out, Act::Free) => m.t < entry::OUT + 0.12 && walker.pace() < 1.2 && walker.y < 0.1 && !walker.fixing,
            (What::In | What::Steal, Act::Entering(..)) => true,
            _ => false,
        };
        if !stays {
            doors.moves.remove(&key);
            continue;
        }
        let Act::Entering(_, since) = walker.act else {
            m.t += dt;
            continue;
        };
        let ends = if m.what == What::Steal { entry::STEAL } else { entry::IN };
        m.t = if w.keeper(m.vehicle) == Some(slot) {
            // What was lost while waiting is made up for.
            let quicker = ((ends - m.t) / (ends - since).max(0.08)).clamp(1.0, 2.5);
            (m.t + dt * quicker).min(ends)
        } else {
            (m.t + dt).min(entry::HOLD.max(m.t))
        };
    }
    doors.seated = sat_now;
}

/// Half sizes and all that is needed to build one car, away from the main thread.
struct Recipe {
    want: Want,
    door: Door,
    club: Option<u32>,
    damage: Damage,
}

fn recipe(w: &World, look: &Look, vehicle: u32, side: f32, remote: bool) -> Option<Recipe> {
    let v = *w.traffic.vehicles.get(vehicle as usize)?;
    let club = crew::style(w, vehicle);
    let door = super::door(Cabin::at(w, vehicle, v.kind.car()))?;
    let slot = vehicle.checked_sub(w.own(0)).unwrap_or(u32::MAX) as usize;
    let wear = look.wears.get(slot).map_or(Wear::default(), |on| on.of_car());
    let damage = w.loose_at(vehicle as usize).and_then(|l| l.empty).map(|e| e.damage);
    let damage = damage.or((w.ride == vehicle).then_some(w.car.damage)).unwrap_or_default();
    let want = Want { vehicle, left: side < 0.0, remote, looks: wear::looks(&damage, true), wear, color: v.color, kind: v.kind };
    Some(Recipe { want, door, club, damage })
}

/// A car that nobody sits in, before anything happened to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub kind: Kind,
    pub club: Option<u32>,
    pub color: u32,
    pub wear: Wear,
}

impl Stand {
    pub fn of(w: &World, look: &Look, vehicle: u32) -> Option<Self> {
        let v = w.traffic.vehicles.get(vehicle as usize)?;
        let slot = vehicle.checked_sub(w.own(0)).unwrap_or(u32::MAX) as usize;
        let wear = look.wears.get(slot).map_or(Wear::default(), |on| on.of_car());
        Some(Self { kind: v.kind, club: crew::style(w, vehicle), color: v.color, wear })
    }

    /// `open` is for one with its windows open, whose door has just moved.
    pub fn shape(&self, open: bool) -> Shape {
        let Self { kind, club, color, wear } = *self;
        match (club, kind) {
            (Some(style), _) => rides::rolling(crew::taken(style), self.wheels()),
            (_, Kind::Own(car)) if wear != Wear::default() => trim::parked(car, rides::own_paint(car, color), wear),
            _ if open => rides::rolling(rides::driven(kind, color), self.wheels()),
            _ => rides::shape(kind, color),
        }
    }

    /// How a car of a player's stands.
    pub fn sits(&self) -> tuning::Sits {
        match (self.club, self.kind) {
            (None, Kind::Own(car)) => tuning::Sits::of(car, self.wear),
            _ => default(),
        }
    }

    pub fn drop(&self) -> f32 {
        self.sits().drop
    }

    pub fn cabin(&self) -> Cabin {
        Cabin::of(self.kind, self.color, self.club)
    }

    /// The wheels in it, each around its own middle.
    pub fn wheels(&self) -> Vec<(Vec3, Shape)> {
        match (self.club, self.kind) {
            (Some(_), _) => crew::wheels(),
            (_, Kind::Own(car)) => trim::standing(car, self.wear),
            _ => rides::wheels(self.kind, self.color),
        }
    }
}

impl Recipe {
    fn make(self) -> Made<Shape> {
        let Want { kind, color, wear, remote, .. } = self.want;
        let car = kind.car();
        let paint = rides::own_paint(car, color);
        let side = if self.want.left { -1.0 } else { 1.0 };
        let on_the_road = rides::from_the_road(car);
        let standing = Stand { kind, club: self.club, color, wear }.shape(true);
        let driven = match self.club {
            Some(style) => crew::taken(style),
            None if on_the_road && !matches!(kind, Kind::Own(_) | Kind::Legend(_)) => rides::driven(kind, color),
            None if remote => trim::loaded(car, paint, wear),
            None => trim::body(car, paint, wear),
        };
        // A door that hangs or is gone is not there to be opened.
        let part = if self.want.left { Part::Left } else { Part::Right };
        let lost = self.damage.step(part) >= 2;
        let whole = self.damage.is_whole();
        let cabin = Cabin::of(kind, color, self.club);
        let usual = if on_the_road { cabin.paint } else { paint };
        let (vacant, cards) = seat::vacant_by_doors(cabin, usual, if on_the_road { Wear::default() } else { wear });
        let in_the_car = |m: &Shape| {
            let mut it = Shape::new();
            it.add(m, cabin.frame());
            it
        };
        let [left, right] = &cards;
        let (card, other) = if self.want.left { (in_the_car(left), in_the_car(right)) } else { (in_the_car(right), in_the_car(left)) };
        let open = |shape: Shape, tires: bool| {
            let bent = if whole { shape.clone() } else { wear::bent(&shape, kind, &self.damage, tires) };
            let mut it = cut(&bent, &self.door, side, &card);
            if !whole {
                wear::hang_all(&mut it.rest, &shape, kind, &self.damage);
            }
            it
        };
        let (stands, drives) = (open(standing, true), open(driven, false));
        let mut frame = drives.frame;
        let floors = seat::floors(car);
        let low = if self.club.is_some() { crew::LOWER } else { 0.0 };
        footwell(&mut frame, &self.door, side, floors.0 - low, floors.1 - low);
        let inside = (!kind.is_legend()).then(|| {
            let mut inside = in_the_car(&vacant);
            inside.add(&other, default());
            if lost {
                inside.add(&card, default());
            }
            inside
        });
        Made {
            standing: stands.rest,
            driven: drives.rest,
            leaves: if lost { Vec::new() } else { drives.leaves },
            frame,
            inside,
            hinge: drives.hinge,
        }
    }
}

/// A car with its door wide open, for the test that looks for flickering.
#[cfg(test)]
pub fn wide_open(kind: Kind, color: u32, side: f32) -> Option<Shape> {
    let door = super::door(Cabin::of(kind, color, None))?;
    let want = Want { vehicle: 0, left: side < 0.0, remote: false, looks: 0, wear: Wear::default(), color, kind };
    let made = Recipe { want, door, club: None, damage: Damage::default() }.make();
    let mut m = made.standing;
    for part in std::iter::once(&made.frame).chain(&made.inside) {
        m.add(part, default());
    }
    for (leaf, place) in made.leaves.iter().zip(door.leaves(side, made.hinge, 1.0)) {
        m.add(leaf, place);
    }
    Some(m)
}

impl<T> Made<T> {
    fn map<U>(self, mut by: impl FnMut(T) -> U) -> Made<U> {
        Made {
            standing: by(self.standing),
            driven: by(self.driven),
            leaves: self.leaves.into_iter().map(&mut by).collect(),
            frame: by(self.frame),
            inside: self.inside.map(by),
            hinge: self.hinge,
        }
    }
}

/// Has a cut made, unless there is one.
fn order(works: &mut Vec<(Want, Work)>, it: Recipe) {
    if works.iter().any(|(want, _)| *want == it.want) {
        return;
    }
    if works.len() >= KEPT {
        works.remove(0);
    }
    let want = it.want;
    works.push((want, Work::Busy(crate::exact::aside(async move { it.make().map(|shape| shape.build()) }))));
}

type Cars<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static mut Mesh3d,
        &'static Transform,
        Option<&'static TrafficBody>,
        Has<PlayerCar>,
        Option<&'static view::Car>,
        Option<&'static MeshMaterial3d<Ghost>>,
        Option<&'static Children>,
        Option<&'static Star>,
    ),
    Or<(With<TrafficBody>, With<PlayerCar>, With<view::Car>)>,
>;

/// Swaps a car with a real opening in for as long as its door moves, and turns the door.
fn hang(
    mut commands: Commands,
    game: Res<Game>,
    session: Res<Session>,
    look: Res<Look>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut doors: ResMut<Doors>,
    mut cars: Cars,
    mut leaves: Query<&mut Transform, (Without<TrafficBody>, Without<PlayerCar>, Without<view::Car>)>,
    mut play: MessageWriter<Play>,
    lows: Res<Lows>,
) {
    let w = &game.world;
    let doors = &mut *doors;
    let dt = doors.dt;
    // What may be needed in a moment is made ahead.
    if w.phase == Phase::Playing && w.life == Life::Alive {
        let soon = match &w.foot {
            Some(walker) => w.at_hand().and_then(|v| Some((v, nearer(w, v, &w.vehicle(v as usize)?, walker)))),
            None => (w.car.speed.abs() < sim::SLOW_ENOUGH + 3.0 && w.clock > 1.0).then_some((w.ride, -1.0)),
        };
        if let Some(it) = soon.and_then(|(vehicle, side)| recipe(w, &look, vehicle, side, false)) {
            order(&mut doors.works, it);
        }
    }
    if doors.moves.is_empty() && doors.swings.is_empty() && doors.evicted.is_empty() {
        doors.cars.clear();
        return;
    }
    for (_, work) in &mut doors.works {
        if let Work::Busy(task) = work && let Some(made) = block_on(poll_once(task)) {
            *work = Work::Done(made.map(|mesh| meshes.add(mesh)));
        }
    }
    // Who holds which door.
    for swing in doors.swings.values_mut() {
        swing.held = false;
    }
    for m in doors.moves.values() {
        let swing = doors.swings.entry(m.vehicle).or_insert(Swing { side: m.side, share: 0.0, flung: 0.0, held: false, rig: None });
        let want = entry::door(m.what, m.t);
        // Somebody else came out on the other side. One door at a time is enough.
        if swing.side != m.side && swing.share < 0.3 {
            (swing.side, swing.share) = (m.side, 0.0);
        }
        if swing.side == m.side {
            sound(&game, m.vehicle, swing.share, want, &mut play);
            (swing.share, swing.held) = (want, true);
        }
    }
    for (&vehicle, swing) in doors.swings.iter_mut().filter(|(_, s)| !s.held) {
        let want = if swing.flung > 0.0 {
            swing.flung -= dt;
            (swing.share + dt / 0.09).min(1.0)
        } else {
            swing.share - dt / SLAM
        };
        sound(&game, vehicle, swing.share, want.max(0.0), &mut play);
        swing.share = want.max(0.0);
    }
    // Which entity stands for each car now.
    let busy: Vec<u32> = doors.swings.keys().copied().chain(doors.evicted.iter().map(|e| e.0)).collect();
    doors.cars.retain(|v, _| busy.contains(v));
    let mut hosts: HashMap<u32, (Entity, bool, bool)> = HashMap::new();
    for (entity, _, place, body, mine, car, ..) in &cars {
        let vehicle = if let Some(body) = body {
            Some(body.0 as u32).filter(|v| busy.contains(v) && !w.is_absent(*v as usize))
        } else if mine {
            w.foot.is_none().then_some(w.ride)
        } else {
            car.and_then(|c| session.remotes.get(c.0)).filter(|r| r.foot.is_none()).map(|r| r.ride)
        };
        if let Some(vehicle) = vehicle.filter(|v| busy.contains(v)) {
            hosts.insert(vehicle, (entity, body.is_some(), car.is_some()));
            doors.cars.insert(vehicle, *place);
            doors.lows.insert(vehicle, lows.of(w, vehicle));
        }
    }
    let mut finished = Vec::new();
    for (&vehicle, swing) in &mut doors.swings {
        let host = hosts.get(&vehicle).copied();
        let beside = w.ride == vehicle && swing.rig.is_some() && w.foot.is_some_and(|me| {
            w.vehicle(vehicle as usize).is_some_and(|b| (b.x - me.x).hypot(b.s - me.s) < LEFT)
        });
        if swing.share <= 0.0 && !swing.held && swing.flung <= 0.0 && !beside || host.is_none() && !swing.held {
            finished.push(vehicle);
            take_down(&mut commands, &mut cars, swing.rig.take());
            continue;
        }
        let Some((entity, stands, remote)) = host else { continue };
        // Their car is another one now, and may have no doors at all. What was open belongs to the one that is gone.
        let now = w.traffic.vehicles.get(vehicle as usize).map(|v| v.kind);
        if swing.rig.as_ref().is_some_and(|r| Some(r.want.kind) != now) {
            take_down(&mut commands, &mut cars, swing.rig.take());
        }
        let Some(it) = recipe(w, &look, vehicle, swing.side, remote) else { continue };
        let (want, door, club) = (it.want, it.door, it.club.is_some());
        if swing.rig.as_ref().is_some_and(|r| r.on != entity) {
            take_down(&mut commands, &mut cars, swing.rig.take());
        }
        let current = swing.rig.as_ref().is_some_and(|r| r.want == want);
        let made = doors.works.iter().find_map(|(w, work)| if let Work::Done(made) = work { (*w == want).then_some(made) } else { None });
        // One for those who drive themselves does until there is one for others.
        let close = || doors.works.iter().find_map(|(w, work)| if let Work::Done(made) = work { (Want { remote, ..*w } == want).then_some(made) } else { None });
        if !current && let Some(made) = made.or_else(|| close().filter(|_| swing.rig.is_none())) {
            take_down(&mut commands, &mut cars, swing.rig.take());
            swing.rig = set_up(&mut commands, &mut cars, &look, made, want, entity, (stands, club), door.leaves(swing.side, made.hinge, swing.share));
        }
        if made.is_none() {
            order(&mut doors.works, it);
        }
        let Some(rig) = &mut swing.rig else { continue };
        if let Ok((_, mut mesh, ..)) = cars.get_mut(entity) && mesh.0 != rig.open {
            // Others say every now and then what it looks like. That holds again once it is shut.
            rig.closed = std::mem::replace(&mut mesh.0, rig.open.clone());
        }
        let places = door.leaves(swing.side, rig.hinge, swing.share);
        for (leaf, place) in rig.leaves.iter().zip(places) {
            if let Ok(mut t) = leaves.get_mut(*leaf) {
                *t = place;
            }
        }
    }
    for vehicle in finished {
        doors.swings.remove(&vehicle);
    }
}

/// The inner side of a door that is open is drawn on that door, and not in the car.
fn take_along(doors: Res<Doors>, mut cards: Query<(&seat::Card, &ChildOf, &mut Visibility)>, parents: Query<&ChildOf>, mut any: Local<bool>) {
    let open: Vec<(Entity, f32)> = doors.swings.values().filter_map(|s| s.rig.as_ref().filter(|r| !r.leaves.is_empty()).map(|r| (r.on, s.side))).collect();
    if open.is_empty() && !*any {
        return;
    }
    *any = !open.is_empty();
    for (card, on, mut seen) in &mut cards {
        // It is in the car, or in the room that is in there.
        let car = [Some(on.parent()), parents.get(on.parent()).ok().map(ChildOf::parent)];
        let gone = open.iter().any(|(it, side)| *side == card.0 && car.contains(&Some(*it)));
        seen.set_if_neq(if gone { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// The catch when it opens, and the thump when it falls shut.
fn sound(game: &Game, vehicle: u32, from: f32, to: f32, play: &mut MessageWriter<Play>) {
    let w = &game.world;
    let (opens, shuts) = (from <= 0.0 && to > 0.0, from > 0.0 && to <= 0.0);
    if !opens && !shuts {
        return;
    }
    let Some(it) = w.traffic.vehicles.get(vehicle as usize) else { return };
    let door = super::door(Cabin::at(w, vehicle, it.kind.car()));
    let mine = w.foot.is_none() && w.ride == vehicle;
    let b = if mine { w.car.body() } else { w.anywhere(vehicle).unwrap_or(w.car.body()) };
    let away = (b.s - w.car.s).abs();
    if hushed(game, vehicle, away) {
        return;
    }
    let (side, faint) = ((b.x - w.car.x) / (3.0 + away * 0.3), 1.0 / (1.0 + away / 30.0));
    let shot = match door.map(|d| d.way) {
        Some(super::Way::Sliding) => shots::sliding_door(shuts),
        Some(_) => shots::car_door(shuts, it.kind.mass()),
        // Nothing to open: over the edge, and a foot on the ground or a seat that gives.
        None if opens => shots::hop(),
        None => shots::step(false),
    };
    play.write(Play(shot.placed(side, faint)));
}

fn set_up(
    commands: &mut Commands,
    cars: &mut Cars,
    look: &Look,
    made: &Made<Handle<Mesh>>,
    want: Want,
    on: Entity,
    (stands, club): (bool, bool),
    places: [Transform; 2],
) -> Option<Rig> {
    let (_, mut mesh, .., ghost, children, star) = cars.get_mut(on).ok()?;
    let open = if stands { &made.standing } else { &made.driven }.clone();
    let closed = std::mem::replace(&mut mesh.0, open.clone());
    let mut spawn = |mesh: &Handle<Mesh>, place: Transform| {
        let mut it = commands.spawn((Mesh3d(mesh.clone()), place, ChildOf(on)));
        match ghost {
            Some(skin) => it.insert(skin.clone()),
            None => it.insert(MeshMaterial3d(look.ink.clone())),
        };
        it.id()
    };
    let leaves = made.leaves.iter().zip(places).map(|(leaf, place)| spawn(leaf, place)).collect();
    let mut others = vec![spawn(&made.frame, default())];
    let mut hidden = Vec::new();
    if stands {
        if star.is_none() {
            others.extend(made.inside.iter().map(|inside| spawn(inside, default())));
            if club {
                // Their bodies, which hop on their own.
                hidden.extend(children.iter().flat_map(|c| c.iter()));
            }
        } else if let Some((shell, inside)) = star.and_then(Star::shell) {
            hidden.push(shell);
            commands.entity(inside).try_insert(Visibility::Visible);
        }
        for &entity in &hidden {
            // What the last rig left behind may be among them, and is as good as gone.
            commands.entity(entity).try_insert(Visibility::Hidden);
        }
    }
    Some(Rig { want, on, closed, open, leaves, hinge: made.hinge, others, hidden })
}

/// The car is as it was.
fn take_down(commands: &mut Commands, cars: &mut Cars, rig: Option<Rig>) {
    let Some(rig) = rig else { return };
    if let Ok((_, mut mesh, ..)) = cars.get_mut(rig.on) && mesh.0 == rig.open {
        mesh.0 = rig.closed;
    }
    for entity in rig.leaves.into_iter().chain(rig.others) {
        commands.entity(entity).try_despawn();
    }
    for entity in rig.hidden {
        if let Ok(mut it) = commands.get_entity(entity) {
            it.try_insert(Visibility::Inherited);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The panel that one sees from inside goes along with its door, armrest and all.
    #[test]
    fn no_door_leaves_its_inner_side_behind() {
        for kind in CarKind::ALL {
            let Some(door) = super::super::door(kind) else { continue };
            let (_, cards) = seat::vacant_by_doors(kind, crate::garage::paint(kind), Wear::default());
            for (side, card) in [-1.0, 1.0].into_iter().zip(cards) {
                assert!(!card.is_empty(), "{kind:?} has no panel on {side}");
                let want = Want { vehicle: 0, left: side < 0.0, remote: false, looks: 0, wear: Wear::default(), color: 0, kind: Kind::Own(kind) };
                let made = Recipe { want, door, club: None, damage: Damage::default() }.make();
                let middle = (door.z.0 + door.z.1) / 2.0;
                let stays = made.inside.iter().flat_map(Shape::faces).find(|f| {
                    let at = f.at.map(|p| Vec3::new(p.x * side, p.y, p.z));
                    at.iter().all(|p| p.x > door.inner - 0.09 && p.y > door.y.0 + 0.1 && p.y < door.y.1) && at.iter().any(|p| p.z < middle) && at.iter().any(|p| p.z > middle)
                });
                assert!(stays.is_none(), "{kind:?}, {side}: {:?}", stays.map(|f| f.at));
            }
        }
    }

    /// Nothing but the frame and the door itself is where one gets in.
    #[test]
    fn an_open_door_leaves_nothing_in_the_way() {
        for kind in CarKind::ALL {
            let Some(door) = super::super::door(kind) else { continue };
            for side in [-1.0, 1.0] {
                let want = Want { vehicle: 0, left: side < 0.0, remote: false, looks: 0, wear: Wear::default(), color: 0, kind: Kind::Own(kind) };
                let made = Recipe { want, door, club: None, damage: Damage::default() }.make();
                let middle = (door.z.0 + door.z.1) / 2.0;
                for (name, part) in [("standing", Some(&made.standing)), ("driven", Some(&made.driven)), ("inside", made.inside.as_ref())] {
                    let across = part.into_iter().flat_map(Shape::faces).find(|f| {
                        let at = f.at.map(|p| Vec3::new(p.x * side, p.y, p.z));
                        let (from, to) = (at[0].min(at[1]).min(at[2]), at[0].max(at[1]).max(at[2]));
                        from.z < middle && to.z > middle && from.x > door.inner && from.y > door.y.0 + 0.02 && from.y < door.y.1 - 0.005
                            && door.arch.is_none_or(|(x, y)| from.x > x || from.y > y)
                    });
                    assert!(across.is_none(), "{kind:?}, {name}, {side}: {:?}", across.map(|f| f.at));
                }
            }
        }
    }
}
