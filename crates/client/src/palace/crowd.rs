//! The audience on the stands. Each stand is one mesh, and the graphics card moves the people in it: every corner says whose
//! it is and of which limb, and `crowd.wesl` does the rest. The processor only says what has happened, and where the ball is
//! when it isn't where it was expected. The three beside the cup are real people with a skeleton, and feel the same.

use bevy::{
    camera::{primitives::Aabb, visibility::{NoAutoAabb, VisibilityRange}},
    pbr::{ExtendedMaterial, MaterialExtension},
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};
use sim::{Event, Road};

use super::*;
use crate::{
    Game,
    art::Ink,
    audio::{GameEvent, gladness},
    people::{Character, rig::{self, JOINTS, Joint}},
    scene::{Ground, Look},
};

/// The same as in `crowd.wesl`.
const MOST: usize = 128;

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
    ball: Vec4,
    drift: Vec4,
    eyes: Vec4,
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
}

/// What everybody around this hole feels.
#[derive(Resource, Clone, Copy)]
pub struct Mood {
    pub kind: Kind,
    /// Seconds since it began.
    pub age: f32,
    /// How glad they are, 0..1.
    pub much: f32,
}

impl Mood {
    /// As long as somebody shows it. The same as in `crowd.wesl`, on average.
    pub fn lasts(&self) -> bool {
        self.age < match self.kind {
            Kind::Calm => 0.0,
            Kind::Cheer => 2.0 + 4.0 * self.much,
            Kind::Ooh => 1.9,
            Kind::Clap => 3.2,
        }
    }
}

#[derive(Resource)]
struct Audience(Handle<Lively>);

/// Somebody on a stand: who it is, and where, looking along -z.
pub type Seat = (Character, Transform);

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Lively>::default())
        .insert_resource(Mood { kind: Kind::Calm, age: 0.0, much: 0.0 })
        .add_systems(Startup, gather)
        .add_systems(Update, (dress, feel).chain().after(crate::scene::Draw));
}

/// The people on one stand, still without their material, and the number of the first.
#[derive(Component)]
struct Stand(usize, Vec<Guest>);

fn seats() -> Vec<Vec<Seat>> {
    putt::holes().iter().flat_map(props::audience).collect()
}

fn gather(mut commands: Commands, mut all: ResMut<Assets<Lively>>) {
    let guests = [Guest::default(); MOST];
    let all_calm = Moods { clock: Vec4::NEG_Y, mood: Vec4::ZERO, here: Vec4::ZERO, ball: Vec4::ZERO, drift: Vec4::ZERO, eyes: Vec4::ZERO, guests };
    commands.insert_resource(Audience(all.add(Lively { base: Ink::default(), extension: Crowd { all: all_calm } })));
}

/// What somebody has in the hand: nothing, a cup, a fan or a phone, as in `crowd.wesl`.
fn holds(k: usize) -> u8 {
    match (rand(k as i32, 72) * 20.0) as u8 {
        0..3 => 1,
        3..5 => 2,
        5..8 => 3,
        _ => 0,
    }
}

/// The hand hangs down from the wrist, and what is in it stands upright once the elbow is bent.
fn gear(kind: u8, k: usize) -> Shape {
    let mut m = Shape::new();
    let color = [0xEF5B5B, 0x2FB5C4, 0xFFC94A, 0xF27AA5][k % 4];
    match kind {
        1 => {
            m.rod(Vec3::new(0.0, -0.09, 0.05), Vec3::new(0.0, -0.09, -0.09), 0.042, 8, color);
            m.rod(Vec3::new(0.0, -0.09, -0.09), Vec3::new(0.0, -0.09, -0.10), 0.046, 8, 0xFFFFFF);
            m.rod(Vec3::new(0.01, -0.09, -0.10), Vec3::new(0.025, -0.10, -0.17), 0.007, 4, 0xEF5B5B);
        }
        2 => {
            m.rod(Vec3::new(0.0, -0.06, 0.0), Vec3::new(0.0, -0.18, 0.0), 0.012, 5, 0xC99A62);
            m.rod(Vec3::new(0.0, -0.27, -0.006), Vec3::new(0.0, -0.27, 0.006), 0.12, 12, color);
        }
        3 => {
            m.cube(Vec3::new(-0.02, -0.11, 0.0), Vec3::new(0.16, 0.014, 0.085), 0x2B2440);
            m.cube(Vec3::new(-0.06, -0.12, -0.02), Vec3::new(0.02, 0.01, 0.02), 0xBFE9FF);
        }
        _ => {}
    }
    m
}

/// Everybody on a stand, limb by limb, each still hanging from the origin.
fn mesh(first: usize, stand: &[Seat]) -> (Mesh, Vec<Guest>) {
    let mut all: Option<Mesh> = None;
    let mut guests = Vec::new();
    for (k, (who, at)) in (first..MOST).zip(stand) {
        let (frame, mut limbs) = rig::limbs(who);
        let ahead = at.rotation * Vec3::NEG_Z;
        guests.push(Guest {
            place: at.translation.extend((-ahead.x).atan2(-ahead.z)),
            build: Vec4::new(frame.thigh + frame.shin + rig::ANKLE, frame.torso, frame.shoulders, frame.waist.0 * 0.5),
            limbs: Vec4::new(frame.arm, frame.forearm, frame.thigh, frame.shin),
            who: Vec4::new(rand(k as i32, 71), f32::from(holds(k)), frame.head, 0.0),
        });
        limbs[Joint::HandR as usize].add(&gear(holds(k), k), Transform::IDENTITY);
        for (joint, limb) in (0..JOINTS).zip(&limbs).filter(|(_, limb)| !limb.is_empty()) {
            let mut part = limb.build();
            part.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[k as f32, joint as f32]; part.count_vertices()]);
            match &mut all {
                Some(all) => all.merge(&part).expect("all made the same way"),
                None => all = Some(part),
            }
        }
    }
    (all.expect("nobody came"), guests)
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, tag: &Ground) {
    let seats = seats();
    let firsts: Vec<usize> = seats.iter().scan(0, |n, stand| Some(std::mem::replace(n, *n + stand.len()))).collect();
    let made = build_all(seats.iter().zip(&firsts).map(|(stand, &first)| move || mesh(first, stand)));
    for ((stand, first), (mesh, guests)) in seats.iter().zip(firsts).zip(made) {
        let feet = || stand.iter().map(|it| it.1.translation);
        let (low, high) = feet().fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
        // With room for arms in the air. The mesh itself knows nothing of where they stand.
        let room = Aabb::from_min_max(low - Vec3::new(1.2, 0.2, 1.2), high + Vec3::new(1.2, 3.0, 1.2));
        let near = VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(0.0, 200.0) };
        commands.spawn((tag.clone(), Stand(first, guests), Mesh3d(meshes.add(mesh)), Transform::default(), Visibility::default(), room, NoAutoAabb, near));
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

/// What the crowd remembers.
#[derive(Default)]
struct Memory {
    /// Time that has passed for them, and how much more has for everybody else.
    clock: f32,
    behind: f32,
    hole: usize,
    /// A car was down, others' balls that were in, and how long ours has been on the rim.
    down: bool,
    holed: u32,
    rim: u32,
    /// The ball rolls, and for how long it hasn't.
    looks: bool,
    rest: f32,
}

/// Notices what has happened, and tells the material when there is something to tell.
fn feel(
    time: Res<Time>,
    game: Res<Game>,
    look: Res<Look>,
    audience: Res<Audience>,
    inks: Res<Assets<Ink>>,
    mut events: MessageReader<GameEvent>,
    mut all: ResMut<Assets<Lively>>,
    mut mood: ResMut<Mood>,
    mut it: Local<Memory>,
) {
    let w = &game.world;
    let Some(round) = w.putt.as_ref().filter(|_| w.road == Road::PuttPalace) else {
        events.clear();
        return;
    };
    let Some(old) = all.get(&audience.0) else { return };
    let mut now = old.extension.all;
    let mut told = false;
    let clock = time.elapsed_secs_wrapped();
    if game.paused {
        it.behind = clock - it.clock;
        if now.clock.y < 0.0 {
            now.clock.y = clock;
            told = true;
        }
    } else {
        let dt = time.delta_secs();
        it.clock = clock - it.behind;
        if now.clock.y >= 0.0 || now.clock.x != it.behind {
            now.clock = Vec4::new(it.behind, -1.0, 0.0, 0.0);
            told = true;
        }
        mood.age += dt;
        let hole = round.map();
        let mut felt: Option<(Kind, f32)> = None;
        if it.hole != round.hole || now.here == Vec4::ZERO {
            // Those of the last hole and of the next one have better things to do.
            *it = Memory { clock: it.clock, behind: it.behind, hole: round.hole, ..default() };
            now.here = Vec4::new(-hole.to - 12.0, -hole.from + 2.0, 0.0, 0.0);
            now.eyes = Vec4::ZERO;
            told = true;
            mood.kind = Kind::Calm;
        }
        for &GameEvent(event) in events.read() {
            match event {
                Event::Sunk(hole, strokes) => felt = Some((Kind::Cheer, gladness(hole, strokes))),
                Event::TooFast | Event::BallLost => felt = Some((Kind::Ooh, 1.0)),
                _ => {}
            }
        }
        let ball = &w.ball;
        let (v, p) = (ball.vel, ball.pos);
        let speed = v.x.hypot(v.s).hypot(v.y);
        // Over the rim and out again, as `audio::caddie` hears it.
        let (away, edge) = ((p.x - hole.cup.0).hypot(p.s - hole.cup.1), hole.floor(hole.cup.0 + CUP_RADIUS + 0.3, hole.cup.1));
        if away < CUP_RADIUS + 0.1 && p.y < edge + sim::BALL_RADIUS - 0.04 {
            it.rim = if p.y < edge { 0 } else { it.rim + 1 };
        } else if std::mem::take(&mut it.rim) > 3 {
            felt = Some((Kind::Ooh, 1.0));
        }
        let down = is_down(w);
        if down && !std::mem::replace(&mut it.down, down) {
            felt = Some((Kind::Clap, 1.0));
        }
        it.down = down;
        let holed = w.guests.iter().filter(|g| g.holed).map(|g| 1 << (g.id % 32)).fold(0, |a, b| a | b);
        if holed & !std::mem::replace(&mut it.holed, holed) != 0 {
            felt = Some((Kind::Cheer, 0.16));
        }
        let busy = mood.kind == Kind::Cheer && mood.lasts();
        if let Some((kind, much)) = felt.filter(|f| !busy || f.0 == Kind::Cheer && f.1 >= mood.much) {
            *mood = Mood { kind, age: 0.0, much };
            now.mood = Vec4::new(kind as u8 as f32, it.clock, much, 0.0);
            told = true;
        }
        it.rest = if speed > 0.4 { 0.0 } else { it.rest + dt };
        let looks = it.rest < 1.6 && !ball.teed;
        if looks != it.looks {
            it.looks = looks;
            now.eyes = Vec4::new(f32::from(u8::from(looks)), it.clock, 0.0, 0.0);
            told = true;
        }
        if looks {
            let here = at(p.x, p.y, p.s);
            let thought = now.ball.truncate() + now.drift.truncate() * (it.clock - now.drift.w).clamp(0.0, 1.5);
            if here.distance(thought) > 0.7 {
                now.ball = here.extend(0.0);
                now.drift = Vec3::new(v.x, 0.0, -v.s).extend(it.clock);
                told = true;
            }
        }
    }
    let light = inks.get(&look.ink).map(|ink| ink.look).filter(|look| *look != old.base.look);
    if (told || light.is_some()) && let Some(mut it) = all.get_mut(&audience.0) {
        it.extension.all = now;
        if let Some(light) = light {
            it.base.look = light;
        }
    }
}
