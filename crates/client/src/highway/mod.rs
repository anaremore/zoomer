//! Cut Up on the screen: a road that never ends and never repeats, though the rules use the
//! same `LAP` of it again and again. See `sim::cutup`.
//!
//! The scenery comes in chunks of 100 m, numbered from the start of the run. Those ahead are
//! built on another thread, one after the other, and handed to the graphics card in small
//! parts, so no frame has much to do. What is behind goes. Nothing here grows with time.
//!
//! When the rules put everything back by a lap, all that stands or lies in the world moves by
//! `back()`, the camera with it, and nobody can tell.
//!
//! A lap is one kind of scenery, and between two of them is a tunnel. In there the light
//! changes, and whatever else could be seen to jump. Another kind of scenery needs a place in
//! `THEMES`, an arm in `build::chunk`, a `CourseLook`, and one more in `protocol::SCENERIES`.
//! Three of them are courses of ours, made of the parts those are made of.
//!
//! A run may begin in any of them: that only says which one the first lap shows.

pub(crate) mod build;
mod show;
mod watch;

use std::collections::{BTreeMap, VecDeque};

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::VisibilityRange,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use sim::{Kind, Road, World as Course, cutup::LAP};

use crate::{
    Game,
    art::{LAMPS, Lamp, Lamps, build_all, lit_by},
    audio::Venue,
    courses::CourseLook,
    epic::puffs::Puffs,
    film::Take,
    rides,
    scene::{Draw, Ground, Look, OnRoad, TrafficBody, spawn_world},
    track::at,
};

pub use show::{AGAIN, Report, Wreck, card, come, in_the_way, is_told, may_choose, pace, report, shot};
pub use watch::{may_go_again, nearest, next, time_left, watch};

const ROAD: Road = Road::CutUp;
/// Meters of road in a chunk, and how many make a lap.
const CHUNK: f32 = 100.0;
const COUNT: i64 = (LAP / CHUNK) as i64;
/// Chunks to be seen ahead and behind. The haze has nearly swallowed the last one.
const AHEAD: i64 = 14;
const BEHIND: i64 = 3;
/// Every run starts here, so these stay, and a new run can begin at once.
const START: std::ops::Range<i64> = -BEHIND..AHEAD + 1;
/// From how far away a simpler version will do, and the smallest face in it (m²).
const AFAR: [(f32, f32); 2] = [(170.0, 0.03), (520.0, 0.25)];

/// Where the tunnel at the end of a lap begins, and how far into the next one it goes.
const TUNNEL: (f32, f32) = (3700.0, 200.0);
/// The light changes between these, where neither end can be seen.
const DUSK: (f32, f32) = (3730.0, 3930.0);
/// In this many steps.
const STEPS: usize = 32;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Theme {
    Coast,
    City,
    /// Midnight Spiral, up where the cedars are.
    Mountain,
    Canyon,
    /// Beach Boulevard.
    Boulevard,
    /// Rough Side, before its lamps come on.
    Rough,
}

/// From sunset through the night into the next day, and through that until the sun is low again.
const THEMES: [Theme; protocol::SCENERIES as usize] = [Theme::Coast, Theme::City, Theme::Mountain, Theme::Canyon, Theme::Boulevard, Theme::Rough];

/// What a run that begins in one of them calls it.
pub fn scenery_name(begins: u8) -> &'static str {
    match THEMES[usize::from(begins) % THEMES.len()] {
        Theme::Coast => "Coast",
        Theme::City => "City",
        Theme::Mountain => "Mountain",
        Theme::Canyon => "Canyon",
        Theme::Boulevard => "Boulevard",
        Theme::Rough => "Rough Side",
    }
}

/// The scenery of a lap of a run that began in the one of that number.
fn theme(lap: i64, begins: u8) -> Theme {
    THEMES[(lap.max(0) as usize + usize::from(begins)) % THEMES.len()]
}

fn light(theme: Theme) -> CourseLook {
    match theme {
        Theme::Coast => CourseLook::sunset(),
        // As dry as the mountain at night: pools of light under the lamps.
        Theme::City => CourseLook::night(),
        Theme::Mountain => crate::spiral::look(),
        Theme::Canyon => {
            use crate::art::tone;
            // The clear day of the beach, with warm dust in the air and red hills far away.
            let mut look = crate::beach::look();
            look.sea = false;
            let p = &mut look.palette;
            (p.haze, p.haze_sun) = (tone(0xF3DDC0, 1300.0), tone(0xFBE9CC, 0.5));
            p.bands[0] = tone(0xF6E6CB, 0.0);
            p.hills = [tone(0xD9A58C, 0.8), tone(0xC4816A, 0.7), tone(0xA9644F, 0.8)];
            look
        }
        Theme::Boulevard => crate::beach::look(),
        Theme::Rough => {
            use crate::art::tone;
            // The same streets some hours before their night: the sun is low and yellow behind the smog, and what
            // it does not reach is already as violet as it will be.
            let (day, evening) = (crate::beach::look(), CourseLook::sunset());
            let mut palette = day.palette.mix(evening.palette, 0.62);
            (palette.haze, palette.haze_sun) = (tone(0xF2C99A, 1100.0), tone(0xFFE0A8, 0.6));
            palette.hills = [tone(0xC9A0A8, 0.8), tone(0xA98AA6, 0.7), tone(0x8C749C, 0.8)];
            CourseLook { palette, light_from: Vec3::new(-6.0, 6.5, -2.4), sea: false, water: evening.water }
        }
    }
}

/// How far the light has got on its way through the sceneries, in steps.
pub fn hour(w: &Course, begins: u8) -> usize {
    let laps = (w.cut.map_or(0, |run| run.laps as usize) + usize::from(begins)) % THEMES.len();
    let share = ((w.car.s - DUSK.0) / (DUSK.1 - DUSK.0)).clamp(0.0, 1.0);
    (laps * STEPS + (share * STEPS as f32) as usize) % (THEMES.len() * STEPS)
}

pub fn look(hour: usize) -> CourseLook {
    let (lap, share) = (hour / STEPS, (hour % STEPS) as f32 / STEPS as f32);
    let (a, b) = (light(theme(lap as i64, 0)), light(theme(lap as i64 + 1, 0)));
    let nearer = if share < 0.5 { a } else { b };
    CourseLook { palette: a.palette.mix(b.palette, share), light_from: a.light_from.lerp(b.light_from, share), ..nearer }
}

pub fn music(hour: usize) -> Venue {
    match theme(((hour + STEPS / 2) / STEPS) as i64, 0) {
        Theme::Coast => Venue::CutUpCoast,
        Theme::City => Venue::CutUpCity,
        Theme::Mountain => Venue::CutUpMountain,
        // The canyon has had the songs of the beach all along.
        Theme::Canyon | Theme::Boulevard => Venue::CutUpCanyon,
        Theme::Rough => Venue::CutUpRough,
    }
}

/// Whether there is a roof over the road, or will be in a moment.
pub fn is_inside(s: f32) -> bool {
    s > TUNNEL.0 - 40.0 || (0.0..TUNNEL.1 + 40.0).contains(&s)
}

/// Whether that place, as our lap of the road counts, is in a tunnel.
pub fn has_roof(w: &Course, s: f32) -> bool {
    let lap = w.cut.map_or(0, |run| run.laps as i64) + s.div_euclid(LAP) as i64;
    let s = s.rem_euclid(LAP);
    // The first lap has none at its start.
    lap >= 0 && s > TUNNEL.0 || lap > 0 && s < TUNNEL.1
}

/// From the end of a lap to its start.
fn back() -> Vec3 {
    at(ROAD, 0.0, 0.0, 0.0) - at(ROAD, 0.0, 0.0, LAP)
}

/// Where a chunk of this number stands now.
fn shift(n: i64, laps: i64) -> Vec3 {
    -back() * (n.div_euclid(COUNT) - laps) as f32
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Scenery>()
        .add_systems(Update, (lay, repaint).chain().after(spawn_world).in_set(Draw))
        .add_plugins((show::plugin, watch::plugin));
}

// ------------------------------------------------------------------ Chunks

/// A chunk of scenery, and its number.
#[derive(Component)]
struct Chunk(i64);

/// One mesh of a chunk.
struct Part {
    mesh: Mesh,
    /// Which version, see `AFAR`.
    version: usize,
    /// Ground that knows the lamps around it.
    wet: bool,
    flat: bool,
}

pub struct Built {
    /// The simplest first: those are what is seen of it when it turns up.
    parts: VecDeque<Part>,
    lamps: Vec<Lamp>,
}

/// The same once the graphics card has it.
#[derive(Clone)]
struct Ready {
    mesh: Handle<Mesh>,
    version: usize,
    wet: bool,
    flat: bool,
}

struct Laid {
    entity: Entity,
    lamps: Vec<Lamp>,
    /// Which list of all `Lamps` is its own.
    list: usize,
    /// Not handed over yet.
    parts: VecDeque<Part>,
    ready: Vec<Ready>,
}

#[derive(Resource, Default)]
pub struct Scenery {
    laid: BTreeMap<i64, Laid>,
    /// The chunk that is being built.
    task: Option<(i64, Task<Built>)>,
    /// What a run starts with.
    start: BTreeMap<i64, (Vec<Ready>, Vec<Lamp>)>,
    /// The same before the graphics card has it.
    prepared: Vec<(i64, Built)>,
    laps: i64,
    /// The scenery of the first lap. All that is laid or made belongs to a run that begins there.
    begins: u8,
}

impl Scenery {
    /// The ground was cleared for it, so nothing from before is left.
    pub fn begin_with(&mut self, begins: u8, prepared: Vec<(i64, Built)>) {
        *self = Scenery { laps: self.laps, begins, prepared, ..default() };
    }
}

/// What every run starts with. Takes a while, so it is made before anybody waits for it.
pub fn prepare(begins: u8) -> Vec<(i64, Built)> {
    START.zip(build_all(START.map(|n| move || make(n, begins)))).collect()
}

fn make(n: i64, begins: u8) -> Built {
    let mut whole = build::chunk(n, begins);
    whole.shape.as_ground();
    let mut parts = VecDeque::new();
    for version in (0..=AFAR.len()).rev() {
        let less = version.checked_sub(1).map(|i| whole.shape.from_afar(AFAR[i].1));
        for (wet, part) in less.as_ref().unwrap_or(&whole.shape).parted().into_iter().enumerate() {
            if !part.is_empty() {
                let (low, high) = part.bounds();
                parts.push_back(Part { mesh: part.build(), version, wet: wet == 1, flat: wet == 1 && high.y - low.y < 9.0 });
            }
        }
    }
    Built { parts, lamps: whole.lamps }
}

/// As many chunks as can be there at once, each with a list of lamps.
const LISTS: usize = (BEHIND + AHEAD + 1) as usize;

fn list_of(n: i64) -> usize {
    n.rem_euclid(LISTS as i64) as usize
}

fn lamps_now(lamps: &[Lamp], by: Vec3) -> Vec<Lamp> {
    lamps.iter().take(LAMPS).map(|l| Lamp { place: l.place + by, ..*l }).collect()
}

/// Room on the graphics card for the corners of the road ahead, and for their order in the faces. All shapes lie in the
/// same large buffer. Is it full, the engine copies all of it into one half as large again, and on a Mac the picture
/// stood still for up to a tenth of a second, in the middle of the drive. It never gets smaller, so it is made large
/// enough before the first run by a shape that nobody sees, and that is gone a moment later.
const ROOM: (usize, usize) = (1_500_000, 5_000_000);

fn room() -> Mesh {
    // Laid out like what `Shape` builds: only then it goes into the same buffer.
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![Vec3::ZERO; ROOM.0])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![Vec3::Y; ROOM.0])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32; 4]; ROOM.0])
        .with_inserted_indices(Indices::U32(vec![0; ROOM.1]))
}

/// Lays the road ahead, and takes up what is behind.
fn lay(
    mut commands: Commands,
    game: Res<Game>,
    look: Res<Look>,
    mut scenery: ResMut<Scenery>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut lit: ResMut<Lamps>,
    mut chunks: Query<(&Chunk, &mut Transform), Without<OnRoad>>,
    mut thrown: Query<&mut Transform, With<OnRoad>>,
    mut air: ResMut<Puffs>,
    mut last: Local<Option<Take>>,
    mut spare: Local<(u32, Option<Handle<Mesh>>)>,
) {
    let w = &game.world;
    let scenery = &mut *scenery;
    if spare.0 == 0 && !scenery.prepared.is_empty() {
        spare.1 = Some(meshes.add(room()));
    }
    // It has to stay until the graphics card has seen it.
    if spare.1.is_some() {
        spare.0 += 1;
        if spare.0 > 4 {
            spare.1 = None;
        }
    }
    let clip = game.film.clip();
    let same = std::mem::replace(&mut *last, clip) == clip;
    if w.road != ROAD {
        if !scenery.laid.is_empty() {
            // The scene has cleared the ground already. What is thrown about stays where it is, so the next run has
            // to know where that was.
            *scenery = Scenery { laps: scenery.laps, begins: scenery.begins, ..default() };
        }
        return;
    }
    // A chase stays between its two ends, on the first lap.
    let laps = w.cut.map_or(0, |run| i64::from(run.laps));
    let before = (scenery.laps, scenery.laid.keys().copied().collect::<Vec<_>>());
    if laps != scenery.laps {
        for (chunk, mut place) in &mut chunks {
            place.translation = shift(chunk.0, laps);
        }
        // Also into a clip and out of it, so that it is all back in its place for the real round.
        let by = back() * (laps - scenery.laps) as f32;
        thrown.iter_mut().for_each(|mut t| t.translation += by);
        // The smoke of the real round is put aside for a clip.
        if same {
            air.carry(by);
        }
        scenery.laps = laps;
    }

    let here = laps * COUNT + (w.car.s / CHUNK).floor() as i64;
    let wanted = here - BEHIND..here + AHEAD + 1;
    scenery.laid.retain(|n, it| {
        let stays = wanted.contains(n);
        if !stays {
            commands.entity(it.entity).despawn();
        }
        stays
    });
    for (n, built) in scenery.prepared.drain(..) {
        let ready = built.parts.into_iter().map(|part| hand_over(part, &mut meshes)).collect();
        scenery.start.insert(n, (ready, built.lamps));
    }
    let spawn = |n: i64, lamps: Vec<Lamp>, commands: &mut Commands| {
        let place = Transform::from_translation(shift(n, laps));
        let entity = commands.spawn((Ground, Chunk(n), place, Visibility::default())).id();
        Laid { entity, lamps, list: list_of(n), parts: default(), ready: default() }
    };
    for (n, (ready, lamps)) in &scenery.start {
        if wanted.contains(n) && !scenery.laid.contains_key(n) {
            let mut it = spawn(*n, lamps.clone(), &mut commands);
            for part in ready {
                put(part, &it, &look, &mut commands);
            }
            it.ready.clone_from(ready);
            scenery.laid.insert(*n, it);
        }
    }
    if let Some((n, task)) = &mut scenery.task
        && let Some(built) = check_ready(task)
    {
        let n = *n;
        scenery.task = None;
        if wanted.contains(&n) && !scenery.laid.contains_key(&n) {
            let mut it = spawn(n, built.lamps, &mut commands);
            it.parts = built.parts;
            scenery.laid.insert(n, it);
        }
    }
    if scenery.task.is_none()
        && let Some(n) = (here..wanted.end).chain(wanted.start..here).find(|n| !scenery.laid.contains_key(n))
    {
        let begins = scenery.begins;
        scenery.task = Some((n, AsyncComputeTaskPool::get().spawn(async move { make(n, begins) })));
    }
    if !before.1.iter().eq(scenery.laid.keys()) || before.0 != laps || lit.0.len() != LISTS {
        lit.0 = vec![vec![]; LISTS];
        for (n, it) in &scenery.laid {
            lit.0[it.list] = lamps_now(&it.lamps, shift(*n, laps));
        }
    }
    // One mesh a frame, the nearest chunk first.
    let next = scenery.laid.range_mut(here..).find(|(_, it)| !it.parts.is_empty()).map(|(_, it)| it);
    if let Some(it) = next
        && let Some(part) = it.parts.pop_front()
    {
        let ready = hand_over(part, &mut meshes);
        put(&ready, it, &look, &mut commands);
        it.ready.push(ready);
    }
}

fn hand_over(part: Part, meshes: &mut Assets<Mesh>) -> Ready {
    Ready { mesh: meshes.add(part.mesh), version: part.version, wet: part.wet, flat: part.flat }
}

fn put(part: &Ready, it: &Laid, look: &Look, commands: &mut Commands) {
    let from = part.version.checked_sub(1).map_or(0.0, |i| AFAR[i].0);
    let to = AFAR.get(part.version).map_or(f32::MAX, |next| next.0);
    let mut new = commands.spawn((
        ChildOf(it.entity),
        Mesh3d(part.mesh.clone()),
        MeshMaterial3d(look.ink.clone()),
        Transform::default(),
        VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(from, to) },
    ));
    if part.wet {
        new.insert(lit_by(it.list));
    }
    // Flat ground has nothing under it to throw a shadow on.
    if part.flat {
        new.insert(NotShadowCaster);
    }
}

// ----------------------------------------------------------------- Traffic

/// The places in the traffic are taken by others all the time, so their looks have to follow.
fn repaint(
    game: Res<Game>,
    look: Res<Look>,
    fresh: Query<(), Added<TrafficBody>>,
    mut bodies: Query<(&TrafficBody, &mut Mesh3d)>,
    mut shown: Local<Vec<(Kind, u32)>>,
) {
    let w = &game.world;
    if !w.is_cut_up() {
        shown.clear();
        return;
    }
    let first = w.own(0) as usize;
    if shown.len() != first || !fresh.is_empty() {
        *shown = vec![(Kind::Taxi, u32::MAX); first];
    }
    for (body, mut mesh) in &mut bodies {
        let (Some(was), Some(v)) = (shown.get_mut(body.0), w.traffic.vehicles.get(body.0)) else { continue };
        let now = (v.kind, rides::style(v.kind, v.color));
        if *was != now
            && let Some(new) = look.bodies.get(&now)
        {
            *was = now;
            mesh.0 = new.clone();
        }
    }
}
