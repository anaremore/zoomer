//! The loud things from the shop: what stands on the roof, what wobbles on the dashboard
//! and what goes off when a round is over, for the player and for everybody they play with.
//! None of it touches the rules.
//!
//! A new one is an entry in `shop::ITEMS` and a table of parts: a `Doll` in `buddies` or
//! `bobbles`, or a `Blast` in `blasts`.
//!
//! The things that go with a car or a ball while it drives work on `crowd::Crowd`, which knows
//! who is there and what they have on: smoke, balls that shine, and gold. All that is in the
//! air is a `puffs::Puff`.

pub mod balls;
pub mod blasts;
pub mod bobbles;
pub mod buddies;
pub mod crowd;
pub mod doll;
pub mod entrance;
pub mod floor;
pub mod midas;
pub mod puffs;
pub mod shows;
pub mod smoke;

use std::collections::HashSet;

use bevy::prelude::*;
use sim::{CarKind, Event, HOLE_HALF_SIZE, Phase};

use crate::{
    film::Aside,
    Game,
    art::Ink,
    cabins::Cabin,
    audio::{Ears, GameEvent, Play, shows as sounds},
    clips,
    courses, feats, garage,
    net::{MAX_PLAYERS, Session, Status, view},
    scene::{Draw, Eye, Look, PlayerCar},
    settings::{Screen, Settings, View},
    track::{at, on_road},
};
use doll::{Cast, Doll, Feel, Puppet, Spring};
use view::Ghost;
pub use view::smooth;

const OTHERS: usize = MAX_PLAYERS - 1;

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Ghost>::default())
        .init_resource::<Groove>()
        .add_systems(Startup, skins)
        .init_resource::<entrance::Arrivals>()
        .init_resource::<crowd::Crowd>()
        .init_resource::<smoke::Hatchery>()
        .add_systems(Update, ((relight, settle_down).chain(), remember_rival, entrance::expect.before(Draw)).in_set(clips::Cast))
        .add_systems(
            Update,
            (entrance::arrive, crowd::gather, (smoke::tires, smoke::dragons, balls::shine, midas::touch)).chain()
                .after(Draw).after(view::Remotes).before(puffs::Drawn).in_set(clips::Cast),
        )
        .add_systems(Update, keep_time.before(Draw).in_set(clips::Cast))
        .add_systems(Update, ((mine, theirs), doll::act).chain().after(entrance::arrive).in_set(clips::Cast));
    puffs::plugin(app);
    shows::plugin(app);
    floor::plugin(app);
}

/// What can be seen through: your own buddy, and the shows of the others.
#[derive(Resource)]
pub struct Skins {
    buddy: Handle<Ghost>,
    pub shows: [Handle<Ghost>; OTHERS],
    /// One for everybody, the player first.
    dragons: [Handle<Ghost>; OTHERS + 1],
}

fn skins(mut commands: Commands, mut ghosts: ResMut<Assets<Ghost>>) {
    let buddy = ghosts.add(Ghost::default());
    let shows = std::array::from_fn(|_| ghosts.add(Ghost::default()));
    let dragons = std::array::from_fn(|_| ghosts.add(Ghost::default()));
    commands.insert_resource(Skins { buddy, shows, dragons });
}

/// Ghosts stand in the same light as everything else.
fn relight(game: Res<Game>, mut ghosts: ResMut<Assets<Ghost>>, mut shown: Local<Option<courses::Hour>>) {
    let now = courses::hour(&game);
    if shown.replace(now) == Some(now) {
        return;
    }
    let look = courses::look(now).palette;
    for (_, ghost) in ghosts.iter_mut() {
        ghost.look = look;
    }
}

/// Paint that moves and spots of light that wander hardly do with effects turned down.
fn settle_down(settings: Res<Settings>, mut inks: ResMut<Assets<Ink>>, mut ghosts: ResMut<Assets<Ghost>>) {
    let still = (1.0 - settings.effects.strength()) * 0.85;
    let off: Vec<_> = inks.iter().filter(|(_, ink)| ink.look.sun.w != still).map(|(id, _)| id).collect();
    for id in off {
        if let Some(mut ink) = inks.get_mut(id) {
            ink.look.sun.w = still;
        }
    }
    let off: Vec<_> = ghosts.iter().filter(|(_, ghost)| ghost.look.sun.w != still).map(|(id, _)| id).collect();
    for id in off {
        if let Some(mut ghost) = ghosts.get_mut(id) {
            ghost.look.sun.w = still;
        }
    }
}

// ------------------------------------------------------------------- Beat

/// Beats since the game was started, in time with the music if there is any.
#[derive(Resource)]
pub struct Groove {
    pub beat: f32,
    /// Seconds from one to the next.
    pub period: f32,
    /// See `Shared::song`. Whoever dances has other moves for another one.
    pub song: u32,
}

impl Default for Groove {
    fn default() -> Self {
        Self { beat: 0.0, period: 0.5, song: 0 }
    }
}

fn keep_time(time: Res<Time<Real>>, ears: Res<Ears>, mut groove: ResMut<Groove>) {
    let dt = time.delta_secs().min(0.1);
    let heard = ears.beat.beat();
    groove.song = ears.beat.song();
    // A picture is always taken at the same moment of a dance.
    groove.period = heard.map_or(0.5, |b| b.period);
    groove.beat += dt / groove.period;
    let Some(heard) = heard else { return };
    let now = std::time::Instant::now();
    let since = if now >= heard.when { (now - heard.when).as_secs_f32() } else { -(heard.when - now).as_secs_f32() };
    // Slips towards it instead of jumping.
    let off = (since / heard.period - groove.beat + 0.5).rem_euclid(1.0) - 0.5;
    groove.beat += off * (dt * 3.0).min(1.0);
}

// ------------------------------------------------------------------ Moods

/// What a car goes through at the moment, as its passengers notice it.
#[derive(Clone, Copy, Debug, Default)]
struct Moment {
    speed: f32,
    /// Forwards and to the right, in m/s².
    pull: Vec2,
    drift: f32,
    /// It is over, and it went well.
    glad: bool,
    scared: bool,
    hit: bool,
    crash: bool,
    /// Still broken, so nobody can come back yet.
    wreck: bool,
}

/// How somebody on or in a car feels about it.
struct Mood {
    spring: Spring,
    t: f32,
    fear: f32,
    joy: f32,
    low: f32,
    hit: f32,
    cry: f32,
    /// Seconds until it may cry again.
    calm: f32,
    /// Where it is, how fast and how far turned, while it is off the car.
    away: Option<(Vec3, Vec3, f32)>,
    /// Seconds since it came back.
    back: f32,
    noise: u32,
}

impl Mood {
    const fn new(spring: Spring) -> Self {
        Self {
            spring,
            t: 0.0,
            fear: 0.0,
            joy: 0.0,
            low: 0.0,
            hit: 99.0,
            cry: 99.0,
            calm: 0.0,
            away: None,
            back: 99.0,
            noise: 0x9E37_79B9,
        }
    }

    /// Holds on with its feet and leans into what is coming.
    const fn buddy() -> Self {
        Self::new(Spring::new(1.7, 0.42))
    }

    /// A weight on a spring, and nothing else.
    const fn bobble() -> Self {
        Self::new(Spring::new(2.5, 0.10))
    }

    /// -1..1
    fn chance(&mut self) -> f32 {
        self.noise = self.noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.noise >> 8) as f32 / (1 << 23) as f32 - 1.0
    }

    fn feel(&mut self, m: &Moment, beat: f32, plastic: bool, dt: f32) -> Feel {
        self.t += dt;
        self.hit = if m.hit { 0.0 } else { self.hit + dt };
        self.cry += dt;
        self.back += dt;
        self.calm -= dt;
        if m.scared {
            self.fear = 1.0;
            // Not every time, or it would not be funny for long.
            if self.calm <= 0.0 && self.chance() > 0.25 {
                (self.cry, self.calm) = (0.0, 11.0);
            }
        }
        self.fear = (self.fear - dt * 0.95).max(0.0);
        self.joy = (self.joy + if m.glad { dt } else { -dt } * 2.5).clamp(0.0, 1.0);
        let fast = ((m.speed - 24.0) / 34.0).clamp(0.0, 1.0) * (1.0 - self.joy);
        self.low += (fast - self.low) * (dt * 3.0).min(1.0);
        let pull = m.pull.clamp_length_max(26.0);
        let (rest, most) = if plastic {
            (Vec2::new(-pull.y * 0.034, pull.x * 0.040), 0.72)
        } else {
            (Vec2::new(pull.y * 0.026, -pull.x * 0.030), 0.50)
        };
        if plastic {
            // The road, the tires and a car that goes sideways.
            let rough = m.speed.min(90.0) * 0.010 + m.drift.abs().min(1.2) * 3.2;
            let kick = Vec2::new(self.chance(), self.chance()) * rough * (dt * 60.0).sqrt() * 0.42;
            self.spring.kick(kick);
        }
        if m.hit {
            let side = self.chance() * 2.0;
            self.spring.kick(Vec2::new(side, 5.0));
        }
        if m.crash {
            let side = self.chance() * 14.0;
            self.spring.kick(Vec2::new(side, -18.0));
        }
        self.spring.step(rest, most, dt);
        Feel {
            t: self.t,
            beat,
            lean: self.spring.at,
            swing: self.spring.speed,
            speed: (m.speed / 80.0).clamp(0.0, 1.0),
            low: self.low,
            // Hides its face for a moment, then thinks better of it.
            fear: (self.fear * 2.2).min(1.0),
            joy: self.joy * self.joy * (3.0 - 2.0 * self.joy),
            flying: self.away.is_some(),
            hit: self.hit,
            cry: self.cry,
        }
    }

    /// Where a buddy is: on its spot, in the air, or on its way back.
    fn whereabouts(&mut self, spot: Transform, moving: Vec3, m: &Moment, road: sim::Road, s: f32, dt: f32) -> Transform {
        if m.crash && self.away.is_none() {
            let side = self.chance() * 5.0;
            let up = 8.5 + self.chance() * 1.5;
            self.away = Some((spot.translation, moving * 0.55 + spot.rotation * Vec3::X * side + Vec3::Y * up, 0.0));
        }
        let Some((p, v, turned)) = &mut self.away else {
            // Drops from above, and lands with a bounce.
            let b = self.back;
            let above = if b < 0.32 { 5.5 * (1.0 - (b / 0.32).powi(2)) } else { 0.0 };
            let squash = if (0.32..1.1).contains(&b) { ((b - 0.32) * 17.0).cos() * (-(b - 0.32) * 5.0).exp() * 0.42 } else { 0.0 };
            return Transform {
                translation: spot.translation + spot.rotation * Vec3::Y * above,
                scale: spot.scale * Vec3::new(1.0 + squash * 0.6, 1.0 - squash, 1.0 + squash * 0.6),
                ..spot
            };
        };
        v.y -= 17.0 * dt;
        *p += *v * dt;
        let (x, s) = on_road(road, *p, s);
        let ground = road.elevation(s) + road.floor(x, s) + 0.15;
        if p.y < ground {
            p.y = ground;
            *v = Vec3::new(v.x * 0.55, v.y.abs() * 0.42, v.z * 0.55);
        }
        *turned += v.length().min(14.0) * dt * 0.9;
        let place = Transform {
            translation: *p,
            rotation: spot.rotation * Quat::from_axis_angle(Vec3::new(0.8, 0.25, 0.55).normalize(), *turned),
            scale: spot.scale,
        };
        if !m.wreck && !m.crash {
            (self.away, self.back) = (None, 0.0);
        }
        place
    }
}

// ------------------------------------------------------------------ Places

/// How high all these triangles are at that place, leaving out what is higher than `under`.
pub fn top(points: &[Vec3], x: f32, z: f32, under: f32) -> f32 {
    points.chunks_exact(3).filter_map(|f| {
        let (a, b, c) = (f[0], f[1] - f[0], f[2] - f[0]);
        let area = b.x * c.z - b.z * c.x;
        if area.abs() < 1e-7 {
            return None;
        }
        let (px, pz) = (x - a.x, z - a.z);
        let (u, w) = ((px * c.z - pz * c.x) / area, (b.x * pz - b.z * px) / area);
        (u >= -1e-4 && w >= -1e-4 && u + w <= 1.0001).then(|| a.y + b.y * u + c.y * w)
    }).filter(|y| *y < under).fold(0.0, f32::max)
}

/// Where a buddy stands in the space of its car: on a flat piece of the roof near the
/// driver, or behind the seats of a car without one.
pub fn stand(kind: CarKind) -> Vec3 {
    if let Some(make) = crate::bikes::make(kind) {
        // Where a second person would sit.
        return make.pillion + Vec3::Z * if kind == CarKind::DirtBike { 0.02 } else { 0.0 };
    }
    // Clear of what is on their roofs anyway: a sign, a blue light, surfboards, and a wall behind.
    match kind {
        CarKind::Taxi => return Vec3::new(0.52, 1.45, 0.58),
        CarKind::Police => return Vec3::new(0.42, 1.455, 0.76),
        // On the rack, where lunch is otherwise, see `cargo`.
        CarKind::Bogetta => return Vec3::new(0.23, 0.757, 1.04),
        CarKind::Woodie => return Vec3::new(0.62, 1.95, 1.20),
        CarKind::IceCream => return Vec3::new(0.47, 2.03, -1.68),
        _ => {}
    }
    static SPOTS: std::sync::Mutex<Vec<(CarKind, Vec3)>> = std::sync::Mutex::new(Vec::new());
    let mut spots = SPOTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(spot) = spots.iter().find(|s| s.0 == kind) {
        return spot.1;
    }
    let mut body = garage::loaded(kind, garage::paint(kind));
    garage::pillars(&mut body, kind, garage::paint(kind));
    let points: Vec<Vec3> = body.points().copied().collect();
    let top = |x: f32, z: f32| top(&points, x, z, f32::MAX);
    let (eye, open) = (garage::fit(kind).eye, garage::roofless(kind));
    // A golf cart has a roof, only no windows.
    let open = open && kind != CarKind::GolfCart;
    let l = kind.spec().half_length;
    let from = if open { eye.z + 0.55 } else { eye.z - 0.1 };
    // At the back of something long, or its own driver would never see it.
    let wish = if l > 4.0 && !open { l - 1.0 } else { from + 0.45 };
    let mut best = (f32::MAX, Vec3::new(0.0, kind.spec().height, from));
    for i in 0..120 {
        for x in [0.52, 0.42, 0.30, 0.0, -0.30] {
            let z = from + i as f32 * 0.12;
            if z > l - 0.25 {
                break;
            }
            let feet = [(0.0, 0.0), (0.15, 0.0), (-0.15, 0.0), (0.0, 0.18), (0.0, -0.18)].map(|(dx, dz)| top(x + dx, z + dz));
            let (low, high) = feet.iter().fold((f32::MAX, 0.0_f32), |(l, h), y| (l.min(*y), h.max(*y)));
            // On what most of the foot is on, and not on top of what pokes out of it.
            let mut sorted = feet;
            sorted.sort_by(f32::total_cmp);
            let sole = sorted[2].max(high - if high - low > 0.12 { 1.0 } else { 0.03 });
            if low < if open { kind.spec().height * 0.5 } else { eye.y } {
                continue;
            }
            // Flat first, then close to the driver, and out of the way of the ball.
            let bad = (high - low) * 7.0 + (z - wish).abs() * 0.35 + (0.52 - x) * 0.75 + (eye.y - low).max(0.0) * 2.0;
            if bad < best.0 {
                // Not quite down on it: a roof is no thicker than a sheet of paper, and shoes showed inside.
                best = (bad, Vec3::new(x, sole + 0.010, z));
            }
        }
    }
    spots.push((kind, best.1));
    best.1
}

/// On the dashboard, looking at the driver.
pub fn dash(cabin: impl Into<Cabin>) -> Transform {
    let cabin = cabin.into();
    let kind = cabin.kind;
    if let Some(at) = crate::bikes::perch(kind) {
        return Transform::from_translation(at).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)).with_scale(Vec3::splat(0.72));
    }
    let (at, size) = crate::panels::perch(cabin);
    Transform::from_translation(garage::fit(kind).eye + at)
        .with_rotation(Quat::from_rotation_y(std::f32::consts::PI - 0.42))
        .with_scale(Vec3::splat(size))
}

/// The lean as somebody feels it who is turned to look the other way.
fn turned(mut feel: Feel, by: f32) -> Feel {
    let turn = Vec2::from_angle(by);
    feel.lean = turn.rotate(feel.lean);
    feel.swing = turn.rotate(feel.swing);
    feel
}

// -------------------------------------------------------------------- Own

/// A doll in the world, and what it was made as.
type Made = Option<(&'static Doll, Cast, Entity)>;

fn same(made: &Made, want: Option<(&'static Doll, Cast)>) -> bool {
    match (made, want) {
        (None, None) => true,
        (Some((doll, cast, _)), Some((want, who))) => std::ptr::eq(*doll, want) && *cast == who,
        _ => false,
    }
}

/// Swaps one doll for another when something else is worn.
fn change<M: Material>(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<M>, made: &mut Made, want: Option<(&'static Doll, Cast)>, small: bool) {
    if same(made, want) {
        return;
    }
    if let Some((.., old)) = made.take() {
        commands.entity(old).despawn();
    }
    *made = want.map(|(doll, cast)| (doll, cast, doll::spawn(commands, meshes, ink, doll, &cast, small, 0)));
}

type Bodies<'w, 's> = Query<'w, 's, (&'static mut Puppet, &'static mut Transform, &'static mut Visibility), (Without<PlayerCar>, Without<Eye>, Without<view::Car>)>;

fn mine(
    mut commands: Commands,
    (time, screen, groove): (Res<Time<Real>>, Res<State<Screen>>, Res<Groove>),
    game: Res<Game>,
    settings: Res<Settings>,
    (look, skins): (Res<Look>, Res<Skins>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut ghosts: ResMut<Assets<Ghost>>,
    mut events: MessageReader<GameEvent>,
    mut play: MessageWriter<Play>,
    car: Single<(&Transform, &Visibility), With<PlayerCar>>,
    mut bodies: Bodies,
    mut made: Local<(Made, Made)>,
    (mut moods, mut last): (Local<Option<(Mood, Mood)>>, Local<f32>),
    mut aside: Local<(Aside<Option<(Mood, Mood)>>, Aside<f32>)>,
) {
    let clip = game.film.clip();
    aside.0.turn(clip, &mut moods);
    aside.1.turn(clip, &mut last);
    let w = &game.world;
    let outfit = settings.worn(w.own_kind());
    let cast = Cast { me: outfit.driver, rival: settings.rival, cuts: feats::cuts(&settings), rides: Some(w.car.kind) };
    let ink: &Handle<Ink> = &look.ink;
    change(&mut commands, &mut meshes, &skins.buddy, &mut made.0, outfit.wear.buddy().map(|d| (d, Cast::default())), false);
    change(&mut commands, &mut meshes, ink, &mut made.1, outfit.wear.bobble().map(|d| (d, cast)), true);
    let mut m = Moment {
        speed: w.car.speed.abs(),
        pull: Vec2::new(w.car.pull.0, w.car.pull.1),
        drift: w.car.drift,
        glad: game.ending().is_some(),
        wreck: w.crashed > 0.0,
        ..default()
    };
    for GameEvent(event) in events.read() {
        match event {
            Event::Hit(_) => m.hit = true,
            Event::NearMiss(..) => m.scared = true,
            Event::Crash => m.crash = true,
            _ => {}
        }
    }
    if made.0.is_none() && made.1.is_none() {
        return;
    }
    let moods = moods.get_or_insert((Mood::buddy(), Mood::bobble()));
    if w.time < *last {
        *moods = (Mood::buddy(), Mood::bobble());
    }
    *last = w.time;
    let dt = if game.paused { 0.0 } else { time.delta_secs().min(0.1) };
    let view = crate::scene::view(&game, &settings);
    let (car, shown) = *car;
    let there = |yes: bool| if yes { *shown } else { Visibility::Hidden };
    if let Some((.., doll)) = made.0
        && let Ok((mut puppet, mut t, mut v)) = bodies.get_mut(doll)
    {
        let was = moods.0.away.is_some();
        puppet.feel = moods.0.feel(&m, groove.beat, false, dt);
        let spot = *car * Transform::from_translation(stand(w.car.kind));
        let moving = car.rotation * Vec3::NEG_Z * w.car.speed;
        *t = moods.0.whereabouts(spot, moving, &m, w.road, w.car.s, dt);
        // The road is worth more than any hot dog.
        let busy = w.phase == Phase::Playing && game.intro().is_none() && !game.film.is_rolling() && w.foot.is_none();
        let quick = (m.speed / 12.0).clamp(0.0, 1.0);
        let modest = busy && moods.0.away.is_none();
        let solid = if modest { 1.0 - quick * 0.55 } else { 1.0 };
        if modest {
            // Ducks out of the wind, and out of the way.
            t.scale *= 1.0 - quick * 0.18;
        }
        view::thin(&mut ghosts, &MeshMaterial3d(skins.buddy.clone()), solid);
        // A car that blinks takes it along, but in the air it is on its own.
        let flies = moods.0.away.is_some() && w.foot.is_none();
        v.set_if_neq(if view.on_board() { Visibility::Hidden } else if flies { Visibility::Inherited } else { there(true) });
        if *screen.get() == Screen::Playing && !view.on_board() && was != moods.0.away.is_some() {
            play.write(Play(if was { sounds::boing() } else { sounds::wheee() }));
        }
    }
    if let Some((.., doll)) = made.1
        && let Ok((mut puppet, mut t, mut v)) = bodies.get_mut(doll)
    {
        let before = moods.1.cry;
        let feel = moods.1.feel(&m, groove.beat, true, dt);
        // Whoever stands on the dial of a bike turns with it.
        let place = crate::bikes::ahead(w.car.kind, w.car.steered) * {
            let cabin = Cabin::mine(w);
            cabin.frame() * dash(cabin)
        };
        puppet.feel = turned(feel, std::f32::consts::PI);
        *t = *car * place;
        v.set_if_neq(there(view != View::Hood));
        let cries = outfit.wear.bobble().is_some_and(|d| std::ptr::eq(d, &bobbles::GOAT));
        if cries && moods.1.cry < before && dt > 0.0 && *screen.get() == Screen::Playing {
            play.write(Play(sounds::scream()));
        }
    }
}

/// Whoever came in right behind us in a match ends up as a figure on the dashboard.
fn remember_rival(session: Res<Session>, mut settings: ResMut<Settings>, mut before: Local<Status>) {
    let now = session.status;
    if std::mem::replace(&mut *before, now) == now || now != Status::Results {
        return;
    }
    let Some(room) = session.played() else { return };
    let order = room.ranking();
    let mut behind = order.into_iter().skip_while(|p| p.id != room.you);
    if behind.next().is_some_and(|p| p.result.is_some_and(|r| r.holed)) && let Some(beaten) = behind.next() {
        settings.rival = Some(beaten.driver);
    }
}

// ----------------------------------------------------------------- Others

/// What is known of somebody else's car, worked out from where it was.
#[derive(Default)]
struct Trace {
    moving: Vec3,
    pull: Vec3,
    ball: f32,
    crashed: bool,
    near: HashSet<u32>,
}

fn theirs(
    mut commands: Commands,
    (time, groove): (Res<Time<Real>>, Res<Groove>),
    game: Res<Game>,
    session: Res<Session>,
    mut meshes: ResMut<Assets<Mesh>>,
    cars: Query<(&view::Car, &Transform, &Visibility, &MeshMaterial3d<Ghost>), Without<Puppet>>,
    mut bodies: Bodies,
    mut made: Local<[(Made, Made); OTHERS]>,
    mut rest: Local<[f32; OTHERS]>,
    mut moods: Local<Vec<(Mood, Mood, Trace)>>,
) {
    let playing = matches!(session.status, Status::Playing | Status::Results);
    if !playing && made.iter().all(|m| m.0.is_none() && m.1.is_none()) {
        return;
    }
    moods.resize_with(OTHERS, || (Mood::buddy(), Mood::bobble(), Trace::default()));
    let dt = time.delta_secs().min(0.1);
    let w = &game.world;
    for (car, place, shown, skin) in &cars {
        let i = car.0;
        let r = session.remotes.get(i).filter(|_| playing);
        let player = r.and_then(|r| session.room.as_ref()?.players.iter().find(|p| p.id == r.id));
        rest[i] -= dt;
        let want = player.map_or((None, None), |p| {
            let cast = Cast { me: p.driver, rival: p.rival, cuts: p.cuts, rides: r.map(|r| r.kind) };
            (p.wear.buddy().map(|d| (d, Cast::default())), p.wear.bobble().map(|d| (d, cast)))
        });
        // Nobody can keep us busy by changing all the time.
        if rest[i] <= 0.0 && !(same(&made[i].0, want.0) && same(&made[i].1, want.1)) {
            change(&mut commands, &mut meshes, &skin.0, &mut made[i].0, want.0, false);
            change(&mut commands, &mut meshes, &skin.0, &mut made[i].1, want.1, true);
            rest[i] = 1.0;
        }
        let dolls = [&made[i].0, &made[i].1].map(|m| m.as_ref().map(|m| m.2));
        if dolls == [None; 2] {
            continue;
        }
        let (buddy, bobble, trace) = &mut moods[i];
        let (Some(r), Some(player)) = (r, player) else { continue };
        let moving = place.rotation * Vec3::NEG_Z * r.car_speed;
        let pull = ((moving - trace.moving) / dt.max(0.001)).clamp_length_max(30.0);
        trace.moving = moving;
        trace.pull = trace.pull.lerp(pull, (dt * 7.0).min(1.0));
        let pull = place.rotation.inverse() * trace.pull;
        let hit = r.ball_speed > trace.ball + 9.0 && (r.ball.s - r.car.s).abs() < 9.0;
        trace.ball = r.ball_speed;
        let mut m = Moment {
            speed: r.car_speed.abs(),
            pull: Vec2::new(-pull.z, pull.x),
            drift: r.drift,
            glad: player.result.is_some_and(|r| r.holed),
            hit,
            crash: r.crashed && !trace.crashed,
            wreck: r.crashed,
            scared: false,
        };
        trace.crashed = r.crashed;
        if m.speed > 25.0 {
            let half = r.kind.spec().half_width;
            for n in 0..w.traffic.vehicles.len() as u32 {
                let close = w.vehicle(n as usize).is_some_and(|b| {
                    (b.s - r.car.s).abs() < 3.5 && (b.x - r.car.x).abs() < half + b.half_width + 0.8
                });
                if n != r.ride && close {
                    m.scared |= trace.near.insert(n);
                } else if !close && !trace.near.is_empty() {
                    trace.near.remove(&n);
                }
            }
        }
        if let Some((mut puppet, mut t, mut v)) = dolls[0].and_then(|d| bodies.get_mut(d).ok()) {
            puppet.feel = buddy.feel(&m, groove.beat + i as f32 * 2.0, false, dt);
            let spot = *place * Transform::from_translation(stand(r.kind));
            *t = buddy.whereabouts(spot, moving, &m, w.road, r.car.s, dt);
            v.set_if_neq(*shown);
        }
        if let Some((mut puppet, mut t, mut v)) = dolls[1].and_then(|d| bodies.get_mut(d).ok()) {
            puppet.feel = turned(bobble.feel(&m, groove.beat, true, dt), std::f32::consts::PI);
            let cabin = Cabin::at(w, r.ride, r.kind);
            *t = *place * cabin.frame() * dash(cabin);
            // From further away it is not even a dot.
            let near = (r.car.s - w.car.s).abs() < 60.0;
            v.set_if_neq(if near { *shown } else { Visibility::Hidden });
        }
    }
}

/// A made-up drive for the shop: bends, brakes, a close one and a good end.
pub fn rehearsal(t: f32, beat: f32, plastic: bool) -> Feel {
    let turn = t.rem_euclid(14.0);
    let part = |from: f32, to: f32| ((turn - from) / (to - from)).clamp(0.0, 1.0);
    let bump = |from: f32, to: f32| (part(from, to) * std::f32::consts::PI).sin();
    let swing = (t * 1.7).sin();
    let wobble = Vec2::new((t * 15.7).sin(), (t * 14.1).cos()) * 0.16;
    let lean = Vec2::new(swing * 0.30 * bump(3.5, 7.5), -0.32 * bump(7.4, 8.4));
    Feel {
        t,
        beat,
        lean: if plastic { lean * 1.5 + wobble } else { lean },
        swing: if plastic { wobble * 14.0 } else { Vec2::ZERO },
        speed: 0.75 * bump(3.0, 9.0),
        low: 0.95 * bump(4.4, 7.6),
        fear: bump(8.0, 9.6),
        joy: bump(9.8, 13.8).powf(0.3),
        flying: false,
        hit: (turn - 1.0).rem_euclid(14.0),
        cry: (turn - 8.0).rem_euclid(14.0),
    }
}

/// The middle of the hole or of the line, for whoever watches from the road before it.
pub fn stage(road: sim::Road, line: bool) -> Transform {
    let s = sim::COURSE_LENGTH;
    let there = Transform::from_translation(at(road, 0.0, 0.0, s)).with_rotation(crate::track::facing(road, s, 0.0));
    if line {
        // At the line the camera looks back at the car.
        there * Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::PI))
    } else {
        there
    }
}

/// How well something at the hole can be seen by somebody who still has to get there.
pub fn sheer(world: &sim::World) -> f32 {
    if world.phase != Phase::Playing {
        return 1.0;
    }
    let left = sim::COURSE_LENGTH - world.car.s;
    if left < -HOLE_HALF_SIZE * 3.0 { 1.0 } else { 0.30 + 0.45 * ((left - 60.0) / 240.0).clamp(0.0, 1.0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cabins::Make, people::seat, shop::Wear};

    /// Whoever looks in from outside sees a small figure stand on the dashboard, with its head behind the glass.
    #[test]
    fn figures_stand_on_the_dashboard() {
        let mut cabins: Vec<Cabin> = (0..20).map(CarKind::from_index).filter(|k| !k.is_bike()).map(Cabin::from).collect();
        for (kind, make) in [
            (CarKind::Sedan, Make::Saloon), (CarKind::Sedan, Make::Hatchback), (CarKind::Sedan, Make::Wagon), (CarKind::Sedan, Make::Limousine), (CarKind::Sedan, Make::Stunt),
            (CarKind::Sedan, Make::Crew), (CarKind::Sedan, Make::Lowrider(0)), (CarKind::GolfCart, Make::Cart), (CarKind::Van, Make::Camper), (CarKind::Van, Make::Cases), (CarKind::Truck, Make::Hauler),
        ] {
            cabins.push(Cabin { kind, make, paint: garage::paint(kind) });
        }
        let mut bad = Vec::new();
        for cabin in cabins {
            let eye = garage::fit(cabin.kind).eye;
            let (at, size) = crate::panels::perch(cabin);
            let glass = garage::glass(cabin);
            // The same goes for the dials.
            for gauge in crate::panels::gauges(cabin) {
                let rim = crate::panels::shown(cabin).transform_point(gauge.at + Vec3::new(0.0, 0.0755 * gauge.size, 0.014));
                if rim.z < glass.ahead(rim.y) {
                    bad.push(format!("a dial of {:?} {:?} is {:.3} behind the glass", cabin.kind, cabin.make, glass.ahead(rim.y) - rim.z));
                }
            }
            let points: Vec<Vec3> = seat::vacant_close(cabin, cabin.paint, Wear::default()).points().copied().collect();
            let (wide, tall) = (0.05 * size, 0.21 * size);
            for (x, z) in [(0.0, 0.0), (wide, 0.0), (-wide, 0.0), (0.0, wide), (0.0, -wide)] {
                // From there on it is the hood that carries it.
                if at.z + z < glass.ahead(at.y) {
                    continue;
                }
                let off = at.y - (top(&points, eye.x + at.x + x, eye.z + at.z + z, eye.y + 0.2) - eye.y);
                if off.abs() > 0.03 {
                    bad.push(format!("{:?} {:?} is {off:.3} over it at {x:.2} {z:.2}", cabin.kind, cabin.make));
                }
            }
            let out = glass.ahead(at.y + tall) - (at.z - wide);
            // There is no pane in these, only its frame, and a figure that fits under all of it is too small to like.
            if out > 0.13 {
                bad.push(format!("{:?} {:?} goes {out:.3} through the glass", cabin.kind, cabin.make));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
