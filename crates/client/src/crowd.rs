//! People who stand about and watch. Those of one place are one mesh, and the graphics card moves them: every corner says
//! whose it is and of which limb, and `crowd.wesl` does the rest. The processor only says what has happened, and where the
//! car and the ball are when they aren't where they were expected.
//!
//! Every course lists its people in `courses::Stage::crowd`, one list for each place. Somebody has a `Way` of standing there
//! and may have something with them. Whoever can be run over or has a job to do is a real person with a skeleton instead.

use std::{collections::HashMap, f32::consts::PI};

use bevy::{
    camera::{primitives::Aabb, visibility::{NoAutoAabb, VisibilityRange}},
    light::NotShadowCaster,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};
use sim::{COUNTDOWN, COURSE_LENGTH, Event, HALF_ROAD, Life, Phase, Road, World, putt::CUP_RADIUS};

use crate::{
    film::Aside,
    Game,
    art::{Facet, Ink, Shape, build_all, scatter},
    audio::{GameEvent, gladness},
    clips::Cast,
    epic::Groove,
    palace,
    people::{Character, rig::{self, Joint}},
    scene::{Ground, Look},
    track::{at, facing},
};

/// The same as in `crowd.wesl`.
const MOST: usize = 240;

pub type Lively = ExtendedMaterial<Ink, Crowd>;

/// One of them, as in `crowd.wesl`.
#[derive(Clone, Copy, Debug, Default, ShaderType)]
struct Guest {
    place: Vec4,
    build: Vec4,
    limbs: Vec4,
    who: Vec4,
}

/// The same as in `crowd.wesl`, where every field is explained.
#[derive(Clone, Copy, ShaderType)]
struct Moods {
    clock: Vec4,
    mood: Vec4,
    here: Vec4,
    spot: Vec4,
    ball: Vec4,
    drift: Vec4,
    eyes: Vec4,
    car: Vec4,
    pace: Vec4,
    near: Vec4,
    music: Vec4,
    guests: [Guest; MOST],
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct Crowd {
    #[uniform(100)]
    all: Moods,
}

impl MaterialExtension for Crowd {
    fn vertex_shader() -> ShaderRef {
        "embedded://zoomer/shaders/crowd_ink.wesl".into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://zoomer/shaders/crowd_prepass.wesl".into()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Calm,
    Cheer,
    Ooh,
    Clap,
    /// The lamps over the start are on, and `much` of them.
    Ready,
}

/// What everybody who saw it feels.
#[derive(Resource, Clone, Copy)]
pub struct Mood {
    pub kind: Kind,
    /// Seconds since it began.
    pub age: f32,
    /// How glad they are, 0..1.
    pub much: f32,
}

impl Default for Mood {
    fn default() -> Self {
        Self { kind: Kind::Calm, age: 0.0, much: 0.0 }
    }
}

impl Mood {
    /// As long as somebody shows it. The same as in `crowd.wesl`, on average.
    pub fn lasts(&self) -> bool {
        self.age < match self.kind {
            Kind::Calm => 0.0,
            Kind::Cheer => 2.0 + 4.0 * self.much,
            Kind::Ooh => 1.9,
            Kind::Clap => 3.2,
            Kind::Ready => 4.0,
        }
    }
}

#[derive(Resource)]
struct Audience(Handle<Lively>);

/// How somebody spends the time. The numbers are in `crowd.wesl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Stands there and watches, as people do.
    Any,
    /// Waves at everybody who comes by.
    Wave,
    Dance,
    /// Lies on the back, feet first, and sits up when there is something to see.
    Lie,
    /// Against a wall behind them, one foot up.
    Lean,
    /// Arms folded, hard to impress, and in time with the music.
    Nod,
    /// Films whoever comes by, with a flash now and then.
    Film,
    /// Looks down the road through binoculars.
    Spy,
    /// Has a call to finish.
    Call,
    /// Lives for a car that comes by sideways.
    Fan,
    /// On something as high as they are placed.
    Sit,
    /// The same in front of a machine, with a hand on its buttons, and moods.
    Play,
    /// Polishes what is in the left hand, and holds it up to the light.
    Polish,
    /// A tray on the right hand, beside the shoulder.
    Serve,
    /// Over a ball, with both hands on a club, and never quite ready.
    Putt,
}

/// What is in the hand, as in `crowd.wesl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    Nothing,
    Cup,
    Fan,
    Phone,
    Umbrella,
}

/// Somebody who watches.
pub struct Seat {
    pub who: Character,
    /// Where they stand, looking along -z.
    pub at: Transform,
    pub way: Way,
    pub holds: Holds,
    /// Anything else they have, each hanging from a joint.
    pub wears: Vec<(Joint, Shape)>,
    /// In a full house nobody needs every crease: how far their skin may be from where it was, see `eased`.
    rough: f32,
    /// See `indoors`.
    inside: bool,
}

impl Seat {
    pub fn new(who: Character, at: Transform, way: Way) -> Self {
        let holds = if way == Way::Film { Holds::Phone } else { Holds::Nothing };
        Self { who, at, way, holds, wears: Vec::new(), rough: 0.0, inside: false }
    }

    pub fn with(self, holds: Holds) -> Self {
        Self { holds, ..self }
    }

    pub fn simpler(self, rough: f32) -> Self {
        Self { rough, ..self }
    }

    /// In a room that the sun doesn't get into, where nobody could see their shadow. Goes for a whole place.
    pub fn indoors(self) -> Self {
        Self { inside: true, ..self }
    }

    /// As drawn, for whoever counts.
    #[cfg(test)]
    pub fn triangles(&self) -> usize {
        let limbs = rig::limbs(&self.who).1;
        limbs.iter().map(|limb| if self.rough > 0.0 { eased(limb, self.rough).triangles() } else { limb.triangles() }).sum()
    }

    pub fn wearing(mut self, joint: Joint, what: Shape) -> Self {
        self.wears.push((joint, what));
        self
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Lively>::default())
        .init_resource::<Mood>()
        .add_systems(Startup, gather)
        .add_systems(Update, (dress, feel).chain().after(crate::scene::Draw).in_set(Cast));
}

/// Somewhere beside the road, looking at it and turned that much towards whoever is coming.
pub fn beside(road: Road, x: f32, y: f32, s: f32, turn: f32) -> Transform {
    let turn = x.signum() * (PI / 2.0 + turn);
    Transform::from_translation(at(road, x, y, s)).with_rotation(facing(road, s, 0.0) * Quat::from_rotation_y(turn))
}

/// Two loose rows of people beside the road.
#[derive(Clone, Copy)]
pub struct Rows {
    pub road: Road,
    /// Where the front one is, and how high.
    pub x: f32,
    pub y: f32,
    /// How far behind it the other one is.
    pub deep: f32,
    /// Room for each of them along the road, in one row.
    pub apart: f32,
    pub ways: &'static [Way],
}

impl Rows {
    /// So many of them on one side, from `s` on.
    pub fn fill(&self, side: f32, s: f32, count: u32, seed: u32) -> Vec<Seat> {
        (0..count)
            .map(|i| {
                let r = |k: i32| rand((seed * 100 + i) as i32, k);
                let row = (i % 3 == 1) as u8 as f32;
                let x = side * (self.x + row * self.deep + r(1) * 0.2);
                let s = s + (i as f32 * 0.8 + r(2) * 0.3) * self.apart;
                let who = Character::random(seed * 1009 + i * 31);
                let holds = if r(3) < 0.15 { Holds::Cup } else { Holds::Nothing };
                Seat::new(who, beside(self.road, x, self.y, s, 0.25 + 0.4 * (r(4) - 0.5)), self.ways[(i as usize + seed as usize) % self.ways.len()]).with(holds)
            })
            .collect()
    }
}

/// The people of one place, still without their material, and the number of the first.
#[derive(Component)]
pub struct Stand(usize, Vec<Guest>);

fn rand(a: i32, b: i32) -> f32 {
    scatter(a * 13 + 7, b * 5 + 43)
}

/// Nobody in particular, standing still.
pub fn calm() -> Lively {
    let guests = [Guest::default(); MOST];
    let [mood, here, spot, ball, drift, eyes, car, pace, near] = [Vec4::ZERO; 9];
    let all_calm = Moods { clock: Vec4::NEG_Y, mood, here, spot, ball, drift, eyes, car, pace, near, music: Vec4::new(2.0, 0.0, 0.0, 0.0), guests };
    Lively { base: Ink::default(), extension: Crowd { all: all_calm } }
}

fn gather(mut commands: Commands, mut all: ResMut<Assets<Lively>>) {
    commands.insert_resource(Audience(all.add(calm())));
}

/// The hand hangs down from the wrist, and what is in it stands upright once the elbow is bent.
fn gear(kind: Holds, k: usize) -> Shape {
    let mut m = Shape::new();
    let color = [0xEF5B5B, 0x2FB5C4, 0xFFC94A, 0xF27AA5][k % 4];
    match kind {
        Holds::Cup => {
            m.rod(Vec3::new(0.0, -0.09, 0.05), Vec3::new(0.0, -0.09, -0.09), 0.042, 8, color);
            m.rod(Vec3::new(0.0, -0.09, -0.09), Vec3::new(0.0, -0.09, -0.10), 0.046, 8, 0xFFFFFF);
            m.rod(Vec3::new(0.01, -0.09, -0.10), Vec3::new(0.025, -0.10, -0.17), 0.007, 4, 0xEF5B5B);
        }
        Holds::Fan => {
            m.rod(Vec3::new(0.0, -0.06, 0.0), Vec3::new(0.0, -0.18, 0.0), 0.012, 5, 0xC99A62);
            m.rod(Vec3::new(0.0, -0.27, -0.006), Vec3::new(0.0, -0.27, 0.006), 0.12, 12, color);
        }
        Holds::Phone => {
            m.cube(Vec3::new(-0.02, -0.11, 0.0), Vec3::new(0.16, 0.014, 0.085), 0x2B2440);
            m.cube(Vec3::new(-0.06, -0.12, -0.02), Vec3::new(0.02, 0.01, 0.02), 0xBFE9FF);
            m.glowing().cube(Vec3::new(-0.02, -0.102, 0.0), Vec3::new(0.145, 0.004, 0.072), 0xBFE9FF).lit();
        }
        _ => {}
    }
    m
}

/// The light of a phone, seen by whoever is filmed. It is only there for a moment now and then.
fn flash() -> Shape {
    let mut m = Shape::new();
    m.glowing();
    for i in 0..4 {
        let turn = Quat::from_rotation_y(i as f32 * PI / 4.0);
        let long = if i % 2 == 0 { 0.5 } else { 0.26 };
        let p = |x: f32, z: f32| Vec3::new(-0.04, -0.14, 0.0) + turn * Vec3::new(x, 0.0, z);
        m.quad(p(-long, 0.0), p(0.0, -0.04), p(long, 0.0), p(0.0, 0.04), 0xFFFFFF);
    }
    m
}

/// Over the head, from the left hand.
fn umbrella(k: usize) -> Shape {
    let color = [0x4E8CFF, 0xFFF6E6, 0xFFB638, 0x2F9E78, 0x9A6BFF][k % 5];
    let mut m = Shape::new();
    let p = |y: f32| Vec3::new(-0.17, y, -0.27);
    m.rod(p(0.30), p(1.36), 0.016, 4, 0xC9C2D6);
    m.lathe(p(1.10), &[(0.66, 0.0), (0.53, 0.15), (0.29, 0.25), (0.0, 0.30)], 8, |_| color);
    m.lathe(p(1.10), &[(0.0, 0.27), (0.65, -0.01)], 8, |_| 0x2B2440);
    m
}

/// The same limb with fewer faces, for those one stands beside: a corner moves onto the next one where that changes the
/// skin by less than `apart`. The rims of sleeves and where two colors meet stay as they are, so nothing tears.
pub fn eased(limb: &Shape, apart: f32) -> Shape {
    let faces: Vec<Facet> = limb.faces().collect();
    let mut known: HashMap<[i32; 3], usize> = HashMap::new();
    let mut spots: Vec<Vec3> = Vec::new();
    let mut ends: Vec<Option<[usize; 3]>> = faces.iter().map(|f| {
        Some(f.at.map(|p| *known.entry((p * 20_000.0).round().as_ivec3().to_array()).or_insert_with(|| {
            spots.push(p);
            spots.len() - 1
        })))
    }).collect();
    let mut around: Vec<Vec<usize>> = vec![Vec::new(); spots.len()];
    let mut edges: HashMap<(usize, usize), i32> = HashMap::new();
    for (i, e) in ends.iter_mut().enumerate() {
        let Some([a, b, c]) = *e else { continue };
        if a == b || b == c || c == a {
            *e = None;
            continue;
        }
        for (p, q) in [(a, b), (b, c), (c, a)] {
            around[p].push(i);
            *edges.entry((p.min(q), p.max(q))).or_default() += 1;
        }
    }
    let mut stays = vec![false; spots.len()];
    // Which way the skin looks at each corner, for what moves there.
    let mut bent = vec![Vec3::ZERO; spots.len()];
    for (face, e) in faces.iter().zip(&ends) {
        for (i, k) in e.iter().flatten().enumerate() {
            bent[*k] += face.normals[i];
        }
    }
    for ((a, b), count) in edges {
        if count != 2 {
            (stays[a], stays[b]) = (true, true);
        }
    }
    for (v, near) in around.iter().enumerate() {
        stays[v] |= near.iter().any(|f| faces[*f].colors[0] != faces[near[0]].colors[0]);
    }
    let way = |[a, b, c]: [usize; 3]| (spots[b] - spots[a]).cross(spots[c] - spots[a]);
    // How far off each corner may already be, from those that moved onto it.
    let mut off = vec![0.0f32; spots.len()];
    for v in (0..spots.len()).chain(0..spots.len()) {
        if stays[v] || around[v].is_empty() {
            continue;
        }
        let mut next: Vec<usize> = around[v].iter().filter_map(|f| ends[*f]).flatten().filter(|u| *u != v).collect();
        next.sort_by(|a, b| spots[*a].distance_squared(spots[v]).total_cmp(&spots[*b].distance_squared(spots[v])).then(a.cmp(b)));
        next.dedup();
        let to = next.iter().copied().find(|&u| {
            let mut gone = 0;
            let fits = around[v].iter().filter_map(|f| ends[*f]).all(|e| {
                if e.contains(&u) {
                    gone += 1;
                    return true;
                }
                let new = way(e.map(|k| if k == v { u } else { k })).normalize_or_zero();
                new.dot(way(e).normalize_or_zero()) > 0.88 && (spots[v] - spots[u]).dot(new).abs() + off[v] < apart
            });
            // More than two would be shared where a limb is as thin as paper.
            fits && gone == 2 && next.iter().filter(|w| **w != u && around[**w].iter().any(|f| ends[*f].is_some_and(|e| e.contains(&u)))).count() == 2
        });
        let Some(u) = to else { continue };
        off[u] = off[u].max(off[v] + apart * 0.25);
        for f in std::mem::take(&mut around[v]) {
            let Some(e) = &mut ends[f] else { continue };
            if e.contains(&u) {
                ends[f] = None;
            } else {
                *e = e.map(|k| if k == v { u } else { k });
                around[u].push(f);
            }
        }
        for w in next {
            around[w].retain(|f| ends[*f].is_some());
        }
    }
    let mut less = Shape::new();
    for (face, e) in faces.iter().zip(&ends) {
        let Some(e) = *e else { continue };
        let at = e.map(|k| spots[k]);
        let flat = face.normals[0] == face.normals[1] && face.normals[1] == face.normals[2];
        let normals = if flat { [way(e).normalize_or(face.normals[0]); 3] } else {
            [0, 1, 2].map(|i| if at[i] == face.at[i] { face.normals[i] } else { bent[e[i]].normalize_or(face.normals[i]) })
        };
        less.put(&Facet { at, normals, colors: face.colors });
    }
    less
}

/// One of them, limb by limb, each still hanging from the origin. `k` is their number among all of them.
fn one(k: usize, it: &Seat) -> (Mesh, Guest) {
    let (frame, mut limbs) = rig::limbs(&it.who);
    if it.rough > 0.0 {
        limbs = limbs.map(|limb| eased(&limb, it.rough));
    }
    let ahead = it.at.rotation * Vec3::NEG_Z;
    // Whoever sits has the hips where the seat is.
    let low = if matches!(it.way, Way::Sit | Way::Play) { frame.shin + rig::ANKLE - frame.waist.1 * 0.6 } else { 0.0 };
    let guest = Guest {
        place: (it.at.translation - Vec3::Y * low).extend((-ahead.x).atan2(-ahead.z)),
        build: Vec4::new(frame.thigh + frame.shin + rig::ANKLE, frame.torso, frame.shoulders, frame.waist.0 * 0.5),
        limbs: Vec4::new(frame.arm, frame.forearm, frame.thigh, frame.shin),
        who: Vec4::new(rand(k as i32, 71), f32::from(it.holds as u8), frame.head, f32::from(it.way as u8)),
    };
    // Whoever films has a phone, umbrella or not.
    let hand = if it.way == Way::Film { Holds::Phone } else { it.holds };
    limbs[Joint::HandR as usize].add(&gear(hand, k), Transform::IDENTITY);
    if it.holds == Holds::Umbrella {
        limbs[Joint::Torso as usize].add(&umbrella(k), Transform::IDENTITY);
    }
    for (joint, shape) in &it.wears {
        limbs[*joint as usize].add(shape, Transform::IDENTITY);
    }
    let light = if it.way == Way::Film { flash() } else { Shape::new() };
    let parts = limbs.iter().chain([&light]).enumerate().filter(|(_, limb)| !limb.is_empty()).map(|(joint, limb)| {
        let mut part = limb.build();
        part.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[k as f32, joint as f32]; part.count_vertices()]);
        part
    });
    (merged(parts), guest)
}

fn merged(parts: impl IntoIterator<Item = Mesh>) -> Mesh {
    let mut parts = parts.into_iter();
    let mut all = parts.next().expect("nobody came");
    parts.for_each(|part| all.merge(&part).expect("all made the same way"));
    all
}

/// The people of one place, ready to be put there.
pub struct Made {
    mesh: Mesh,
    stand: Stand,
    room: Aabb,
    inside: bool,
}

/// Makes everybody. That takes long enough to be seen, so it is done together with the rest of the course.
pub fn make(seats: &[Vec<Seat>]) -> Vec<Made> {
    let count: usize = seats.iter().map(Vec::len).sum();
    assert!(count <= MOST, "{count} people, and room for {MOST}");
    // One at a time, as nearly all of them can be in the same place.
    let mut people = build_all(seats.iter().flatten().enumerate().map(|(k, it)| move || one(k, it))).into_iter();
    let mut first = 0;
    let places = seats.iter().map(|stand| {
        let feet = || stand.iter().map(|it| it.at.translation);
        let (low, high) = feet().fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
        let (meshes, guests): (Vec<_>, Vec<_>) = people.by_ref().take(stand.len()).unzip();
        let made = Made {
            mesh: merged(meshes),
            stand: Stand(first, guests),
            // With room for arms in the air. The mesh itself knows nothing of where they stand.
            room: Aabb::from_min_max(low - Vec3::new(1.2, 0.2, 1.2), high + Vec3::new(1.2, 3.4, 1.2)),
            inside: stand.iter().all(|it| it.inside),
        };
        first += stand.len();
        made
    });
    places.collect()
}

/// Puts everybody in their places.
pub fn fill(commands: &mut Commands, meshes: &mut Assets<Mesh>, tag: &Ground, made: Vec<Made>) {
    for it in made {
        let near = VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(0.0, 200.0) };
        let mut place = commands.spawn((tag.clone(), it.stand, Mesh3d(meshes.add(it.mesh)), Transform::default(), Visibility::default(), it.room, NoAutoAabb, near));
        if it.inside {
            place.insert(NotShadowCaster);
        }
    }
}

fn dress(mut commands: Commands, audience: Res<Audience>, mut all: ResMut<Assets<Lively>>, new: Query<(Entity, &Stand), Added<Stand>>) {
    for (e, stand) in &new {
        if let Some(mut all) = all.get_mut(&audience.0) {
            all.extension.all.guests[stand.0..][..stand.1.len()].copy_from_slice(&stand.1);
        }
        commands.entity(e).insert(MeshMaterial3d(audience.0.clone()));
    }
}

/// Everybody, wherever they are.
const EVERYWHERE: Vec4 = Vec4::new(-1e9, 1e9, 0.0, 0.0);

/// What the crowd remembers.
#[derive(Default)]
struct Memory {
    /// Time that has passed for them, and how much more has for everybody else.
    clock: f32,
    behind: f32,
    /// Which course it is, and which of its holes.
    here: Option<(Road, usize)>,
    /// A car was down, others' balls that were in, and how long ours has been on the rim.
    down: bool,
    holed: u32,
    rim: u32,
    /// The ball rolls, and for how long it hasn't.
    looks: bool,
    rest: f32,
    /// How many lamps are on over the start, and 4 once it has begun.
    lamps: u32,
    /// Where the car was, and how long ago it frightened somebody.
    car: Vec3,
    calm: f32,
    /// What the material was told last.
    told: Option<Moods>,
}

/// Something that people have seen: what they feel, how much of it, and how far from where. 0 is everywhere.
struct Felt {
    kind: Kind,
    much: f32,
    at: Vec4,
}

impl Felt {
    fn new(kind: Kind, much: f32) -> Self {
        Self { kind, much, at: Vec4::ZERO }
    }

    fn around(self, at: Vec3, reach: f32) -> Self {
        Self { at: at.extend(reach), ..self }
    }
}

/// Notices what has happened, and tells the material when there is something to tell.
fn feel(
    time: Res<Time>,
    game: Res<Game>,
    (look, groove): (Res<Look>, Res<Groove>),
    audience: Res<Audience>,
    inks: Res<Assets<Ink>>,
    mut events: MessageReader<GameEvent>,
    mut all: ResMut<Assets<Lively>>,
    mut mood: ResMut<Mood>,
    mut it: Local<Memory>,
    mut aside: Local<(Aside<Memory>, Aside<Mood>)>,
) {
    let clip = game.film.clip();
    aside.1.turn(clip, &mut mood);
    let turned = aside.0.turn(clip, &mut it);
    let w = &game.world;
    let Some(old) = all.get(&audience.0) else { return };
    let mut now = old.extension.all;
    let mut told = false;
    if turned && let Some(was) = it.told {
        (now, told) = (Moods { guests: now.guests, ..was }, true);
    }
    let clock = time.elapsed_secs_wrapped();
    if game.paused {
        it.behind = clock - it.clock;
        if now.clock.y < 0.0 {
            now.clock.y = clock;
            told = true;
        }
    } else {
        let dt = time.delta_secs();
        // The game's clock starts again once an hour. That of the crowd goes on, or everything they saw would be yet to come.
        if clock - it.behind + 60.0 < it.clock {
            it.behind -= time.wrap_period().as_secs_f32();
        }
        it.clock = clock - it.behind;
        if now.clock.y >= 0.0 || now.clock.x != it.behind {
            now.clock = Vec4::new(it.behind, -1.0, 0.0, 0.0);
            told = true;
        }
        mood.age += dt;
        let here = (w.road, w.putt.as_ref().map_or(0, |round| round.hole));
        if it.here != Some(here) {
            *it = Memory { clock: it.clock, behind: it.behind, here: Some(here), told: it.told, ..default() };
            // On the putting course those of the last hole and of the next one have better things to do.
            now.here = w.putt.as_ref().map(|round| round.map()).map_or(EVERYWHERE, |hole| Vec4::new(-hole.to - 12.0, -hole.from + 2.0, 0.0, 0.0));
            (now.eyes, now.car, now.pace) = (Vec4::ZERO, Vec4::ZERO, Vec4::ZERO);
            now.near = Vec4::ZERO;
            told = true;
            mood.kind = Kind::Calm;
        }
        let events = events.read().map(|e| e.0);
        let felt = if w.putt.is_some() { on_the_green(w, events, &mut it) } else { on_the_road(w, events, &mut it, &now, dt) };
        // A cheer is only cut short by something at least as big.
        let busy = mood.kind == Kind::Cheer && mood.lasts();
        if let Some(felt) = felt.filter(|f| !busy || f.kind != Kind::Clap && f.much >= mood.much) {
            *mood = Mood { kind: felt.kind, age: 0.0, much: felt.much };
            now.mood = Vec4::new(felt.kind as u8 as f32, it.clock, felt.much, 0.0);
            now.spot = felt.at;
            told = true;
        }
        let (v, p) = (w.ball.vel, w.ball.pos);
        it.rest = if v.x.hypot(v.s).hypot(v.y) > 0.4 { 0.0 } else { it.rest + dt };
        let looks = it.rest < 1.6 && !w.ball.teed && w.mode == sim::Mode::Golf;
        if looks != it.looks {
            it.looks = looks;
            now.eyes = Vec4::new(f32::from(u8::from(looks)), it.clock, 0.0, 0.0);
            told = true;
        }
        if looks {
            let here = at(w.road, p.x, p.y, p.s);
            if here.distance(expected(now.ball, now.drift, it.clock, 1.5)) > 0.7 {
                let along = facing(w.road, p.s, 0.0) * Vec3::new(v.x, 0.0, -v.s);
                // The lawn is small enough to see all of it.
                now.ball = here.extend(if w.putt.is_some() { 1e4 } else { 70.0 });
                now.drift = along.extend(it.clock);
                told = true;
            }
        }
        if w.putt.is_none() {
            told |= watch_car(w, &mut now, &mut it, dt);
        }
        told |= hear(&groove, &mut now.music, it.clock, dt);
    }
    let light = inks.get(&look.ink).map(|ink| ink.look).filter(|look| *look != old.base.look);
    if (told || light.is_some()) && let Some(mut it) = all.get_mut(&audience.0) {
        it.extension.all = now;
        if let Some(light) = light {
            it.base.look = light;
        }
    }
    if told {
        it.told = Some(now);
    }
}

/// Tells them the beat of the music once it isn't where they take it to be, and which song it is. They count on from
/// where they are and slip towards it, so that nobody jumps.
fn hear(groove: &Groove, music: &mut Vec4, clock: f32, dt: f32) -> bool {
    let (speed, song) = (1.0 / groove.period, (groove.song % 3) as f32);
    let count = clock * music.x + music.y;
    // Left and right take two beats.
    let off = (groove.beat - count + 1.0).rem_euclid(2.0) - 1.0;
    if off.abs() < 0.04 && (speed - music.x).abs() < 0.004 && song == music.z {
        return false;
    }
    let count = count + off * (dt * 4.0).min(1.0);
    *music = Vec4::new(speed, count - clock * speed, song, 0.0);
    true
}

/// Where the crowd takes something to be that was somewhere and moved on: the same sum as in `crowd.wesl`.
fn expected(was: Vec4, moves: Vec4, clock: f32, longest: f32) -> Vec3 {
    was.truncate() + moves.truncate() * (clock - moves.w).clamp(0.0, longest)
}

/// From how far away people look at a car.
const SIGHT: f32 = 60.0;

/// Tells them where the car is once it isn't where they take it to be.
fn watch_car(w: &World, now: &mut Moods, it: &mut Memory, dt: f32) -> bool {
    let car = &w.car;
    let here = at(w.road, car.x, 0.0, car.s);
    let speed = (here - std::mem::replace(&mut it.car, here)) / dt.max(0.001);
    if here.distance(expected(now.car, now.pace, it.clock, 1.0)) < 0.35 && now.car.w > 0.0 {
        return false;
    }
    // Not when it was put somewhere else.
    let speed = if speed.length() < 150.0 { speed } else { Vec3::ZERO };
    now.car = here.extend(SIGHT);
    now.pace = speed.extend(it.clock);
    // Sideways it takes more room.
    let wide = if w.phase == Phase::Playing { 3.7 + 6.0 * car.drift.abs().min(0.8) } else { 0.0 };
    now.near = Vec4::new(wide, car.drift.abs(), 0.0, 0.0);
    true
}

/// What there is to see on a road.
fn on_the_road(w: &World, events: impl Iterator<Item = Event>, it: &mut Memory, now: &Moods, dt: f32) -> Option<Felt> {
    let car = at(w.road, w.car.x, 0.0, w.car.s);
    let mut felt = None;
    let start = at(w.road, 0.0, 0.0, sim::GRID);
    let lamps = match w.phase {
        Phase::Ready(left) if left <= COUNTDOWN => (COUNTDOWN - left) as u32 + 1,
        Phase::Playing if w.clock < 1.0 => 4,
        _ => 0,
    };
    let before = std::mem::replace(&mut it.lamps, lamps);
    if lamps != before {
        felt = match lamps {
            0 => None,
            4 if before == 0 => None,
            4 => Some(Felt::new(Kind::Cheer, 0.9).around(start, 130.0)),
            _ => Some(Felt::new(Kind::Ready, lamps as f32).around(start, 130.0)),
        };
    }
    for event in events {
        let new = match event {
            Event::Holed | Event::Finished => Felt::new(Kind::Cheer, 1.0).around(at(w.road, 0.0, 0.0, COURSE_LENGTH), 220.0),
            Event::Crash | Event::Thrown(_) => Felt::new(Kind::Ooh, 1.0).around(car, 110.0),
            Event::Drift(_, points) if points > 150.0 => Felt::new(Kind::Cheer, (points / 900.0).clamp(0.3, 0.9)).around(car, 90.0),
            Event::Flew(seconds, ..) => Felt::new(Kind::Cheer, (seconds / 2.5).clamp(0.3, 0.9)).around(car, 90.0),
            Event::Stunt(_, points) if points > 100.0 => Felt::new(Kind::Cheer, (points / 700.0).clamp(0.3, 0.8)).around(car, 90.0),
            Event::Trick(.., points) if points > 80.0 => Felt::new(Kind::Cheer, (points / 500.0).clamp(0.35, 0.9)).around(car, 90.0),
            Event::WallPass(_, points) if points > 60.0 => Felt::new(Kind::Cheer, (points / 500.0).clamp(0.35, 0.8)).around(car, 90.0),
            Event::CutUp(_, tight, points) if tight || points > 120.0 => Felt::new(Kind::Cheer, 0.35).around(car, 80.0),
            _ => continue,
        };
        felt = Some(new);
    }
    let holed = holed(w);
    if holed & !std::mem::replace(&mut it.holed, holed) != 0 {
        felt = felt.or(Some(Felt::new(Kind::Cheer, 0.5).around(at(w.road, 0.0, 0.0, COURSE_LENGTH), 220.0)));
    }
    // That was close: past them at speed, nearly over the edge.
    it.calm += dt;
    let (spec, turn) = (w.car.kind.spec(), w.car.yaw + w.car.drift);
    let edge = HALF_ROAD - w.car.x.abs() - spec.half_width * turn.cos().abs() - spec.half_length * turn.sin().abs();
    if felt.is_none() && edge < 0.5 && w.car.speed > 22.0 && it.calm > 2.5 && w.life == Life::Alive {
        let near = now.guests.iter().any(|g| g.place.truncate().distance_squared(car) < 6.5 * 6.5);
        if near {
            it.calm = 0.0;
            // Once it is past, and whoever wasn't there didn't notice.
            felt = Some(Felt::new(Kind::Ooh, 0.5).around(car, 13.0));
        }
    }
    felt
}

/// Which of the others have their ball in.
fn holed(w: &World) -> u32 {
    w.guests.iter().filter(|g| g.holed).map(|g| 1 << (g.id % 32)).fold(0, |a, b| a | b)
}

/// What there is to see around a hole of the putting course.
fn on_the_green(w: &World, events: impl Iterator<Item = Event>, it: &mut Memory) -> Option<Felt> {
    let hole = w.putt.as_ref()?.map();
    let mut felt = None;
    for event in events {
        match event {
            Event::Sunk(hole, strokes) => felt = Some(Felt::new(Kind::Cheer, gladness(hole, strokes))),
            Event::TooFast | Event::BallLost => felt = Some(Felt::new(Kind::Ooh, 1.0)),
            _ => {}
        }
    }
    // Over the rim and out again, as `audio::caddie` hears it.
    let p = w.ball.pos;
    let (away, edge) = ((p.x - hole.cup.0).hypot(p.s - hole.cup.1), hole.floor(hole.cup.0 + CUP_RADIUS + 0.3, hole.cup.1));
    if away < CUP_RADIUS + 0.1 && p.y < edge + sim::BALL_RADIUS - 0.04 {
        it.rim = if p.y < edge { 0 } else { it.rim + 1 };
    } else if std::mem::take(&mut it.rim) > 3 {
        felt = Some(Felt::new(Kind::Ooh, 1.0));
    }
    let down = palace::is_down(w);
    if down && !std::mem::replace(&mut it.down, down) {
        felt = Some(Felt::new(Kind::Clap, 1.0));
    }
    it.down = down;
    let holed = holed(w);
    if holed & !std::mem::replace(&mut it.holed, holed) != 0 {
        felt = Some(Felt::new(Kind::Cheer, 0.16));
    }
    felt
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    /// The shader finds everybody by a number that goes on from one place to the next.
    #[test]
    fn everybody_has_a_number_of_their_own() {
        let seat = |i: u32| Seat::new(Character::random(i), Transform::from_xyz(i as f32, 0.0, 0.0), Way::Any);
        let made = make(&[vec![seat(1), seat(2)], vec![seat(3).indoors()]]);
        let numbers = |it: &Made| {
            let Some(VertexAttributeValues::Float32x2(all)) = it.mesh.attribute(Mesh::ATTRIBUTE_UV_0) else { panic!("no numbers") };
            let mut all: Vec<usize> = all.iter().map(|uv| uv[0] as usize).collect();
            all.dedup();
            all
        };
        assert_eq!(made.iter().map(numbers).collect::<Vec<_>>(), [vec![0, 1], vec![2]]);
        assert_eq!(made.iter().map(|it| (it.stand.0, it.stand.1.len(), it.inside)).collect::<Vec<_>>(), [(0, 2, false), (2, 1, true)]);
        assert_eq!(made[1].stand.1[0].place.x, 3.0);
    }
}
