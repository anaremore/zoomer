//! The Back Nine Car Club: the people, their lowriders, and everything else on the
//! block that moves. They are loud, vain and terrible at putting.

use bevy::{camera::visibility::NoFrustumCulling, light::NotShadowCaster};
use sim::{Event, Kind, Phase, Vehicle, World};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::*;
use crate::{
    Game,
    art::Ink,
    audio::GameEvent,
    bodywork::{self, Hull, RUBBER, SEAL, Top, grounded, lamp, mirror, plate},
    people::{
        Character,
        barks::{Barks, Moment, Who},
        parts,
        rig::{self, Joint, Person, Pose},
    },
    scene::{CHROME, DARK, Eye, Ground, LAMP, PAINT, TAIL},
    settings::Settings,
};

/// Candy paint. None of it pink or red.
const CANDY: [Rgb; 6] = [0x6A4BC4, 0x17A398, 0xD9902E, 0x3C6FC4, 0x4F9A5C, 0x8C4F96];
/// How many different lowriders there are.
pub const STYLES: u32 = 6;

// ---------------------------------------------------------------- Lowriders

const BOAT: Hull = Hull {
    half: (0.89, 2.13),
    sill: 0.15,
    belt: &[(-2.13, 0.68), (-1.9, 0.74), (-0.8, 0.77), (0.9, 0.78), (1.9, 0.76), (2.13, 0.72)],
    crown: 0.03,
    corners: (0.13, 0.12),
    arches: [(-1.36, 0.33), (1.30, 0.33)],
    axle: 0.28,
    flare: 0.0,
    hole: Some((0.74, -0.6, 1.3)),
    bed: None,
};

/// Wire wheels on thin white-wall tires.
fn wires(center: Vec3, side: f32) -> Shape {
    let (r, w) = (0.29, 0.09);
    let mut it = Shape::new();
    it.lathe(Vec3::ZERO, &[(r * 0.6, -w), (r, -w), (r, w * 0.8), (r * 0.94, w), (r * 0.74, w * 1.03), (r * 0.70, w * 0.9)], 20, |i| {
        if i == 3 { PAINT } else { RUBBER }
    });
    it.lathe(Vec3::ZERO, &[(r * 0.71, w * 1.02), (r * 0.66, w * 1.08), (r * 0.60, w * 0.5), (0.0, w * 0.3)], 20, |i| if i < 2 { GOLD } else { RUBBER });
    for i in 0..14 {
        let a = i as f32 / 14.0 * TAU;
        it.rod(v(a.sin() * r * 0.64, w * 0.85, a.cos() * r * 0.64), v(a.sin() * 0.03, w * 1.1, a.cos() * 0.03), 0.007, 3, CHROME);
    }
    it.lathe(Vec3::ZERO, &[(0.05, w * 0.4), (0.05, w * 1.2), (0.0, w * 1.35)], 6, |_| GOLD);
    let mut m = Shape::new();
    m.add(&it, Transform::from_translation(center).with_rotation(Quat::from_rotation_z(-side * FRAC_PI_2)));
    m
}

/// The part that stays on the ground when the rest goes up.
fn rolling() -> Shape {
    let mut m = Shape::new();
    for z in [BOAT.arches[0].0, BOAT.arches[1].0] {
        for side in [-1.0, 1.0] {
            m.add(&wires(v(side * 0.80, 0.29, z), side), Transform::IDENTITY);
        }
        m.rod(v(-0.75, 0.29, z), v(0.75, 0.29, z), 0.04, 5, SEAL);
    }
    grounded(&mut m, 0.86, 2.15);
    m
}

/// Everything above the axles.
fn riding(paint: Rgb, style: u32) -> Shape {
    let hull = &BOAT;
    let mut m = hull.build(paint);
    let trim = [CREAM, GOLD, MINT][style as usize % 3];
    // Two tones, with the club's argyle in between.
    hull.panel(&mut m, (-0.95, 0.90), (0.50, 0.86), trim);
    for i in 0..7 {
        let z = -0.80 + i as f32 * 0.26;
        let p = |dz: f32, t: f32| hull.on_side(z + dz, t) + Vec3::X * 0.014;
        m.quad(p(0.0, 0.52), p(-0.11, 0.68), p(0.0, 0.84), p(0.11, 0.68), if i % 2 == 0 { paint } else { DARK });
    }
    let (low, high) = [
        ((0.79, -0.72, 1.36), (0.66, -0.20, 0.92)),
        ((0.79, -0.72, 1.62), (0.67, -0.20, 1.02)),
        ((0.79, -0.72, 1.30), (0.68, -0.24, 0.98)),
    ][style as usize % 3];
    let top = Top { y: (0.77, 1.24), low, high, posts: &[0.42], open: false };
    top.sides(&mut m, if style % 2 == 0 { paint } else { trim });
    top.roof(&mut m, if style % 2 == 0 { trim } else { paint });
    m.surface(Surface::Lit);
    for z in [-0.62, 0.62] {
        hull.seam(&mut m, z, (0.05, 1.0));
    }
    m.cube(hull.on_side(0.42, 0.93) + Vec3::X * 0.008, v(0.03, 0.025, 0.15), CHROME);
    // Chrome wherever there is room for it.
    hull.band(&mut m, (0.17, 0.225), 0.018, |z| z.abs() < 0.90, CHROME);
    hull.band(&mut m, (0.30, 0.46), 0.075, |z| z.abs() > 1.95, CHROME);
    mirror(&mut m, v(0.84, 0.86, -0.52), 0xC9C2D6);
    for x in [0.47, 0.70] {
        lamp(&mut m, v(x, 0.58, -2.125), 0.072, true, LAMP);
    }
    // Tail lamps like stacked bullets, on fins.
    m.surface(Surface::Paint);
    m.block_at(0.80, (0.70, 0.90), (0.05, 1.45, 2.12), (0.025, 1.95, 2.15), paint);
    m.surface(Surface::Lit);
    for (x, y) in [(0.80, 0.72), (0.66, 0.59), (0.48, 0.59)] {
        lamp(&mut m, v(x, y, 2.14), 0.055, false, TAIL);
    }
    // Light under the doors, so everybody sees how low it is.
    m.glowing().cube(v(0.70, 0.155, 0.0), v(0.05, 0.03, 1.7), [LIME, CYAN, VIOLET][style as usize % 3]);
    m.surface(Surface::Lit);
    m.mirrored();
    m.cube(v(0.0, 0.58, -2.12), v(0.72, 0.13, 0.04), RUBBER);
    for i in 0..11 {
        m.cube(v(-0.32 + i as f32 * 0.064, 0.58, -2.145), v(0.02, 0.12, 0.015), CHROME);
    }
    plate(&mut m, v(0.0, 0.50, 2.205), ["LOW 9", "B9CC", "PAR T", "2 PUTT", "HOP 18", "FORE U"][style as usize % 6]);
    // Two crossed clubs and a ball across the bonnet.
    for side in [-1.0_f32, 1.0] {
        let y = |z: f32| bodywork::curve(hull.belt, z) + 0.034;
        let (a, b) = (v(side * 0.40, y(-0.95), -0.95), v(-side * 0.34, y(-1.85), -1.85));
        m.rod(a, b, 0.018, 4, GOLD);
        m.rod(b, b + v(side * 0.17, 0.0, -0.05), 0.03, 4, GOLD);
    }
    // A bird on the nose, about to take off.
    for side in [-1.0, 1.0] {
        m.rod(v(0.0, 0.76, -2.08), v(side * 0.15, 0.85, -1.94), 0.018, 4, CHROME);
    }
    // A golf ball on the aerial.
    m.rod(v(0.78, 0.74, 1.72), v(0.80, 1.40, 1.90), 0.007, 4, CHROME);
    m.sphere(v(0.80, 1.40, 1.90), Vec3::splat(0.045), (5, 8), |_, _| PAINT);
    // The spare wheel sits outside, on the boot.
    if style % 2 == 1 {
        let mut spare = Shape::new();
        spare.lathe(Vec3::ZERO, &[(0.0, -0.06), (0.25, -0.06), (0.25, 0.05), (0.18, 0.08), (0.0, 0.085)], 18, |i| if i == 3 { GOLD } else { trim });
        m.add(&spare, Transform::from_xyz(0.0, 0.80, 2.02).with_rotation(Quat::from_rotation_x(1.25)));
    }
    m
}

pub fn lowrider(paint: Rgb, style: u32) -> Shape {
    let mut m = riding(paint, style);
    m.add(&rolling(), Transform::IDENTITY);
    m
}

/// Which vehicles belong to the club. They go about in packs: whoever shares a stretch
/// of the same lane at the start stays in it, wherever they end up later.
#[derive(Resource, Default)]
pub struct Club {
    ours: Vec<bool>,
    /// A lowrider of each style in one piece, for whoever takes one.
    pub whole: Vec<Handle<Mesh>>,
}

impl Club {
    pub fn gather(&mut self, world: &World) {
        self.ours = world.traffic.vehicles.iter().map(|v| world.road == ROAD && ours(v)).collect();
    }

    pub fn has(&self, vehicle: usize) -> bool {
        self.ours.get(vehicle) == Some(&true)
    }

    pub fn is_empty(&self) -> bool {
        !self.ours.contains(&true)
    }

    /// What another player drives, if they took it from the club.
    pub fn taken(&self, vehicle: usize, color: u32) -> Option<&Handle<Mesh>> {
        self.whole.get((color % STYLES) as usize).filter(|_| self.has(vehicle))
    }
}

/// What a vehicle that somebody took from traffic looks like, if it was the club's.
pub fn ride(world: &World, vehicle: u32) -> Option<Shape> {
    let it = world.traffic.vehicles.get(vehicle as usize).filter(|v| world.road == ROAD && ours(v))?;
    let style = it.color % STYLES;
    Some(taken(style))
}

/// How much lower people sit in one of these than in an ordinary car.
pub const LOWER: f32 = 0.17;

/// With its windows open, to see who took it.
fn taken(style: u32) -> Shape {
    lowrider(CANDY[style as usize], style).opened(0.77, crate::rides::LINING)
}

fn ours(it: &Vehicle) -> bool {
    // 300 m of lane, in the units that positions come in.
    let pack = it.start.div_euclid(sim::TICK_RATE as i64 * 256 * 300) as i32;
    it.kind == Kind::Car && rand(pack, (it.x * 10.0) as i32) < 0.34
}

pub fn whole(meshes: &mut Assets<Mesh>) -> Vec<Handle<Mesh>> {
    (0..STYLES).map(|i| meshes.add(taken(i).build())).collect()
}

/// The meshes of the lowriders in traffic: wheels, then bodies by style.
pub struct Fleet {
    wheels: Handle<Mesh>,
    bodies: Vec<Handle<Mesh>>,
}

impl Fleet {
    pub fn new(meshes: &mut Assets<Mesh>) -> Self {
        let bodies = (0..STYLES).map(|i| meshes.add(riding(CANDY[i as usize], i).build())).collect();
        Self { wheels: meshes.add(rolling().build()), bodies }
    }

    /// Dresses a vehicle that is already placed by somebody else.
    pub fn dress(&self, commands: &mut Commands, ink: &Handle<Ink>, vehicle: Entity, color: u32, phase: f32) {
        commands.entity(vehicle).insert(Mesh3d(self.wheels.clone())).with_child((
            Mesh3d(self.bodies[(color % STYLES) as usize].clone()),
            MeshMaterial3d(ink.clone()),
            Transform::default(),
            Moves { s: None, how: How::Hop { home: Transform::IDENTITY, phase, hard: 0.45 } },
        ));
    }
}

/// How the club feels about its paint right now.
#[derive(Resource, Default)]
pub struct Temper {
    /// Seconds of honking left.
    left: f32,
    last: f32,
}

impl Temper {
    /// How loud somebody is leaning on their horn: twice short, then once long.
    pub fn honking(&self) -> f32 {
        let on = matches!(self.left, 1.75..1.9 | 1.4..1.6 | 0.05..1.25);
        if on { 0.75 } else { 0.0 }
    }
}

/// Hands out horns and insults when somebody touches a lowrider, and welcomes those
/// who come up to their corner.
pub fn take_offence(
    time: Res<Time<Real>>,
    game: Res<Game>,
    settings: Res<Settings>,
    club: Res<Club>,
    mut events: MessageReader<GameEvent>,
    mut barks: ResMut<Barks>,
    mut temper: ResMut<Temper>,
) {
    let w = &game.world;
    if game.paused || w.road != ROAD || w.phase != Phase::Playing {
        temper.left = 0.0;
        events.clear();
        return;
    }
    temper.left = (temper.left - time.delta_secs()).max(0.0);
    let before = std::mem::replace(&mut temper.last, w.car.s);
    if settings.drivers_talk && before < CORNER && (CORNER..CORNER + 20.0).contains(&w.car.s) {
        barks.butt_in(Who::Crew, Moment::Start);
    }
    for GameEvent(event) in events.read() {
        let Some(moment) = offence(w, &club, event) else { continue };
        if temper.left <= 0.0 {
            temper.left = 1.9;
        }
        if settings.drivers_talk {
            barks.butt_in(Who::Crew, moment);
        }
    }
}

/// What the club thinks of something that just happened, if it happened to one of its cars.
fn offence(w: &World, club: &Club, event: &Event) -> Option<Moment> {
    let moment = match event {
        Event::Crash => Moment::Crash,
        Event::Bump(_) | Event::Rammed(_) => Moment::Hit,
        _ => return None,
    };
    let close = |b: sim::Body| (b.s - w.car.s).abs() < 6.5 && (b.x - w.car.x).abs() < 3.2;
    let ours = (0..w.traffic.vehicles.len()).filter(|&i| club.has(i) && w.loose_at(i).is_some());
    ours.filter_map(|i| w.vehicle(i)).any(close).then_some(moment)
}

/// Where the lookouts call out whoever is coming.
const CORNER: f32 = 2330.0;

// ------------------------------------------------------------------- People

/// Everybody's clothes. Mint argyle is compulsory, the rest is a matter of pride.
const CREW: [&str; 10] = [
    "body=broad; skin=plain:umber; hair=bald:ink; face=beard:ink; hat=none; glasses=aviators:ink/amber; top=argyle:mint/cream; bottoms=tracksuit:ink/mint; shoes=golf:cream/ink; gloves=golf:cream; celebration=slow_clap",
    "body=compact; skin=plain:honey; hair=ponytail:ink; hat=visor:mint/cream; glasses=sunglasses:ink/amber; top=argyle:mint/amber; bottoms=shorts:tan/ink; shoes=trainers:mint/cream; celebration=fist_pump",
    "body=tall; skin=freckles:porcelain; hair=curls:rust; hat=none; glasses=round:black; top=argyle:cream/mint; bottoms=plus_fours:pine/cream; shoes=golf:cream/pine; celebration=bow",
    "body=round; skin=plain:copper; hair=short:ink; face=handlebar:ink; hat=flat_cap:mint/amber; glasses=none; top=argyle:mint/cream; bottoms=chinos:tan/ink; shoes=golf:brown/cream; gloves=driving:brown; celebration=sprinkler",
    "body=regular; skin=plain:espresso; hair=curls:ink; hat=none; glasses=sunglasses:amber/ink; top=argyle:amber/mint; bottoms=tracksuit:mint/cream; shoes=trainers:cream/mint; celebration=aeroplane",
    "body=regular; skin=plain:peach; hair=mullet:blond; face=moustache:blond; hat=visor:cream/mint; top=argyle:mint/plum; bottoms=checks:amber/pine; shoes=sandals:brown/cream; celebration=sprinkler",
    "body=broad; skin=rosy:peach; hair=horseshoe:silver; face=scowl:silver; hat=bucket:mint/cream; top=argyle:pine/mint; bottoms=shorts:cream/ink; shoes=boots:tan/ink; celebration=slow_clap",
    "body=tall; skin=plain:chestnut; hair=short:ink; hat=bucket:cream/mint; glasses=goggles:mint/amber; top=argyle:mint/cream; bottoms=tracksuit:pine/cream; shoes=trainers:cream/amber; celebration=fist_pump",
    "body=compact; skin=plain:umber; hair=short:silver; hat=visor:amber/cream; glasses=round:black; top=argyle:cream/mint; bottoms=plus_fours:mint/amber; shoes=golf:cream/brown; celebration=bow",
    "body=regular; skin=plain:copper; hair=ponytail:brown; hat=flat_cap:cream/mint; top=argyle:mint/amber; bottoms=chinos:ink/amber; shoes=boots:black/mint; celebration=aeroplane",
];

/// Big Birdie runs the block. Short, round, crowned, and has never sunk a putt.
const BOSS: &str = "body=round; skin=plain:umber; hair=curls:silver; hat=crown:amber/mint; glasses=aviators:ink/amber; top=tuxedo:mint/cream; bottoms=plus_fours:cream/amber; shoes=golf:cream/amber; gloves=golf:cream; celebration=bow";

fn crew(i: usize) -> Character {
    Character::from_text(CREW[i % CREW.len()])
}

/// One arm folded under the other, chin up.
fn unimpressed(it: &Character) -> Pose {
    let frame = parts::build(it).0;
    let mut pose = rig::idle(1.0);
    let y = frame.thigh + frame.shin + frame.torso * 0.60;
    for side in [-1.0, 1.0] {
        pose.reach(&frame, side, v(-side * 0.13, y + side * 0.035, -frame.chest.1 - 0.12));
    }
    pose.turn(Joint::Head, Quat::from_rotation_x(0.16));
    pose
}

/// Where the ear is, for phones: right hand up beside the head.
fn on_the_phone(it: &Character) -> (Pose, Vec3) {
    let frame = parts::build(it).0;
    let mut pose = rig::idle(2.4);
    let ear = v(0.17, frame.thigh + frame.shin + frame.torso + 0.26, -0.04);
    pose.reach(&frame, 1.0, ear + v(0.05, -0.06, 0.0));
    (pose, ear)
}

/// Both hands up at the eyes, looking down the road.
fn watching(it: &Character) -> (Pose, Vec3) {
    let frame = parts::build(it).0;
    let mut pose = rig::idle(0.0);
    let eyes = v(0.0, frame.thigh + frame.shin + frame.torso + 0.27, -0.25);
    for side in [-1.0, 1.0] {
        pose.reach(&frame, side, eyes + v(side * 0.09, -0.03, 0.0));
    }
    (pose, eyes)
}

fn binoculars(m: &mut Shape, at: Vec3) {
    for side in [-1.0, 1.0] {
        m.rod(at + v(side * 0.05, 0.0, 0.05), at + v(side * 0.06, 0.0, -0.16), 0.045, 8, DARK);
        m.rod(at + v(side * 0.06, 0.0, -0.16), at + v(side * 0.06, 0.0, -0.165), 0.036, 8, CYAN);
    }
}

/// Someone who stands there for good, with something in their hands.
fn statue(plot: &mut Plot, i: usize, act: usize, x: f32, y: f32, s: f32, turn: f32) {
    let who = crew(i);
    let mut m = match act {
        0 => rig::figure(&who, &unimpressed(&who)),
        1 => {
            let (pose, ear) = on_the_phone(&who);
            let mut m = rig::figure(&who, &pose);
            m.cube(ear, v(0.02, 0.17, 0.08), DARK);
            m.glowing().cube(ear - Vec3::X * 0.012, v(0.004, 0.14, 0.065), CYAN).lit();
            m
        }
        2 => {
            let (pose, eyes) = watching(&who);
            let mut m = rig::figure(&who, &pose);
            binoculars(&mut m, eyes);
            m
        }
        _ => rig::figure(&who, &rig::idle(i as f32)),
    };
    // Chains, because of course.
    let frame = parts::build(&who).0;
    let neck = frame.thigh + frame.shin + frame.torso;
    m.ring(v(0.0, neck - 0.20, -frame.chest.1 - 0.035), 0.05, 0.02, GOLD);
    plot.put(&m, x, y, s, turn);
}

// ------------------------------------------------------------ Where they are

/// The corner by their garage: a flatbed trailer with a putting green on it.
const GREEN: (f32, f32) = (17.2, 2560.0);
const GREEN_HIGH: f32 = 1.15;

/// Turned from facing along the road to facing the road from `side`.
fn to_road(side: f32) -> f32 {
    side * FRAC_PI_2
}

fn trailer() -> Shape {
    let mut m = Shape::new();
    let (w, l, h) = (1.45, 5.4, GREEN_HIGH);
    m.cube(v(0.0, h - 0.16, 0.0), v(w * 2.0, 0.3, l * 2.0), 0x5B4F75);
    m.cube(v(0.0, h, 0.0), v(w * 2.0 - 0.1, 0.03, l * 2.0 - 0.1), 0x4F9A5C);
    // Mown in stripes, by somebody with a ruler.
    for i in 0..9 {
        let z = -l + 0.65 + i as f32 * 1.17;
        m.cube(v(0.0, h + 0.012, z), v(w * 2.0 - 0.12, 0.012, 0.58), 0x6DB36A);
    }
    for z in [-3.4, -2.6, 2.6, 3.4] {
        for side in [-1.0, 1.0] {
            m.add(&bodywork::steel(v(side * 1.2, 0.42, z), 0.42, 0.26, side, (CREAM, GOLD)), Transform::IDENTITY);
        }
    }
    // Bulbs all along the edge that faces the street.
    m.glowing();
    for i in 0..19 {
        m.sphere(v(-w - 0.03, h - 0.16, -l + 0.36 + i as f32 * 0.57), Vec3::splat(0.055), (4, 6), |_, _| if i % 2 == 0 { WARM } else { AMBER });
    }
    m.surface(Surface::Lit);
    // The hole, which has never been used, and its flag.
    m.lathe(v(0.35, h + 0.022, HOLE_AT), &[(0.15, 0.0), (0.0, 0.0)], 14, |_| DARK);
    m.rod(v(0.35, h, HOLE_AT), v(0.35, h + 2.2, HOLE_AT), 0.018, 5, CREAM);
    let top = h + 2.2;
    for (a, b) in [(1.0, 1.0), (-1.0, 1.0)] {
        let p = |z: f32, y: f32| v(0.35 + a * 0.006, top - y, HOLE_AT + z * b);
        let q = [p(0.0, 0.5), p(0.75, 0.25), p(0.75, 0.2), p(0.0, 0.0)];
        if a > 0.0 { m.quad(q[3], q[2], q[1], q[0], MINT) } else { m.quad(q[0], q[1], q[2], q[3], MINT) };
    }
    // A sign along the side, for whoever drives past.
    let mut sign = Shape::new();
    words(&mut sign, "BACK NINE CAR CLUB   PRIVATE GREEN", Vec3::ZERO, 0.20, 9.0, CREAM);
    m.add(&sign, Transform::from_xyz(-w - 0.012, h - 0.27, 0.0).with_rotation(Quat::from_rotation_y(-FRAC_PI_2)).with_scale(v(1.0, 1.0, 1.0)));
    m
}

/// Where the cup is on the trailer, along it.
const HOLE_AT: f32 = -3.4;

/// Big enough to need two people, and four car batteries.
fn boombox() -> Shape {
    let mut m = Shape::new();
    m.cube(v(0.0, 0.42, 0.0), v(1.7, 0.84, 0.42), 0x4B4468);
    m.cube(v(0.0, 0.42, 0.20), v(1.62, 0.76, 0.05), 0x2E2743);
    for x in [-0.52, 0.52] {
        m.ring(v(x, 0.38, 0.235), 0.29, 0.045, CHROME);
        let mut cone = Shape::new();
        cone.lathe(Vec3::ZERO, &[(0.26, 0.02), (0.10, -0.03), (0.07, 0.02), (0.0, 0.04)], 16, |i| if i == 0 { 0x6E6A86 } else { GOLD });
        m.add(&cone, Transform::from_xyz(x, 0.38, 0.24).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    }
    m.cube(v(0.0, 0.33, 0.24), v(0.36, 0.24, 0.04), CREAM);
    m.glowing();
    for i in 0..7 {
        m.cube(v(-0.15 + i as f32 * 0.05, 0.57 + rand(i, 2) * 0.04, 0.24), v(0.032, 0.08 + rand(i, 2) * 0.1, 0.03), if i < 5 { LIME } else { AMBER });
    }
    m.surface(Surface::Lit);
    m.rod(v(-0.7, 0.84, 0.0), v(-0.6, 1.05, 0.0), 0.03, 5, CHROME);
    m.rod(v(0.7, 0.84, 0.0), v(0.6, 1.05, 0.0), 0.03, 5, CHROME);
    m.rod(v(-0.6, 1.05, 0.0), v(0.6, 1.05, 0.0), 0.04, 6, CHROME);
    m
}

pub(super) fn build(plot: &mut Plot) {
    plot.put(&trailer(), GREEN.0, 0.0, GREEN.1, 0.0);
    // On the sidewalk in front of the garage.
    for (n, (x, s, act, turn)) in [
        (17.9, 2589.6, 0, 0.35), (17.2, 2591.0, 1, -0.3), (18.4, 2598.2, 0, -0.2), (17.4, 2599.6, 3, 0.6),
        (16.4, 2607.6, 1, 0.5), (17.6, 2608.8, 0, 0.1), (18.3, 2610.2, 3, -0.5),
    ].into_iter().enumerate() {
        statue(plot, n, act, x, 0.14, s, to_road(1.0) + turn);
    }
    // Lookouts on the freeway, on the garage, and one on a bucket at the first block.
    for (n, (x, y, s, turn)) in [
        (-15.4, 9.0, 1561.1, PI), (15.6, 9.0, 1561.1, PI + 0.3),
        (20.4, 6.36, 2591.0, PI - 0.4), (17.0, 0.55, 262.0, PI - 0.6), (-17.2, 0.14, 1713.0, PI + 0.5),
    ].into_iter().enumerate() {
        statue(plot, n + 5, 2, x, y, s, turn);
    }
    let mut bucket = Shape::new();
    bucket.lathe(Vec3::ZERO, &[(0.24, 0.0), (0.19, 0.41), (0.0, 0.41)], 12, |_| CREAM);
    plot.put(&bucket, 17.0, 0.14, 262.0, 0.0);
    // More of them at the other corners, minding the cars.
    for (n, (x, s, act, turn)) in [
        (-16.2, 2546.0, 0, 0.2), (-17.4, 2547.2, 1, -0.4), (-16.8, 2573.0, 0, 0.0),
        (17.0, 2142.0, 0, 0.3), (17.9, 2143.2, 1, -0.2), (-16.8, 2118.5, 3, 0.2),
        (17.2, 1212.0, 0, 0.4), (16.6, 1213.4, 3, -0.3), (17.4, 262.8, 1, 0.8),
    ].into_iter().enumerate() {
        statue(plot, n + 2, act, x, 0.14, s, to_road(x.signum()) + turn);
    }
    // Parked at the curb with nothing to prove.
    for (n, (x, s)) in [(17.6, 1222.0), (-17.4, 2585.0), (17.4, 2154.0)].into_iter().enumerate() {
        plot.put(&lowrider(CANDY[n + 1], n as u32 + 1), x, 0.14, s, if x > 0.0 { 0.0 } else { PI });
    }
}

// ------------------------------------------------------------- What moves

#[derive(Component)]
pub struct Moves {
    /// Where along the road, to leave alone whatever is far away.
    s: Option<f32>,
    how: How,
}

enum How {
    /// A car body on hydraulics.
    Hop { home: Transform, phase: f32, hard: f32 },
    /// Somebody dancing or waving.
    Dance { step: fn(f32) -> Pose, phase: f32 },
    /// The boss, the putter and the ball.
    Boss,
    Putter { base: Transform },
    Putt { base: Transform },
    /// Grows a little on every beat.
    Thump { home: Transform },
    /// Across the freeway: from the middle of the deck, which way, and how fast.
    Flow { middle: Transform, lane: f32, speed: f32, phase: f32 },
    /// Flies along with the player and looks down at the road.
    Helicopter,
    Rotor,
    Beam,
}

/// Beats per second of whatever the boombox plays.
const BEAT: f32 = 1.55;
/// Half as wide as the freeway is long.
const DECK: f32 = 128.0;

/// Height, nose up and leaning, from three switches and no self-control.
fn hop(t: f32, hard: f32) -> (f32, f32, f32) {
    let u = (t * 0.10).fract();
    let ease = |a: f32, b: f32| ((u - a) / 0.03).min((b - u) / 0.03).clamp(0.0, 1.0);
    let bounce = (t * 5.2).sin().abs().powf(0.7);
    let (front, side, all) = (ease(0.0, 0.34), ease(0.40, 0.62), ease(0.68, 0.90));
    let nose = front * bounce * 0.24 * hard;
    let lean = side * (t * 2.6).sin().signum() * (t * 2.6).sin().abs().powf(0.3) * 0.13 * hard;
    (all * (0.30 + 0.05 * bounce) * hard + nose * 0.4, nose, lean)
}

fn hopped(home: &Transform, t: f32, hard: f32) -> Transform {
    let (up, nose, lean) = hop(t, hard);
    // The nose goes up about the back axle.
    let pivot = Transform::from_xyz(0.0, 0.29, BOAT.arches[1].0);
    let tilt = Transform::from_rotation(Quat::from_rotation_x(nose) * Quat::from_rotation_z(lean));
    *home * Transform::from_xyz(0.0, up, 0.0) * pivot * tilt * Transform::from_translation(-pivot.translation)
}

/// Seconds between two putts, how far the ball goes, and when it is struck.
const PUTT: f32 = 7.0;
const STRUCK: f32 = 2.9;
/// The putter hangs from here, between the shoulders.
const PIVOT: Vec3 = Vec3::new(0.0, 1.16, -0.10);

/// How far the putter has swung, in radians. Positive is towards the hole.
fn swing(t: f32) -> f32 {
    let t = t % PUTT;
    let ease = |a: f32, b: f32| { let u = ((t - a) / (b - a)).clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) };
    -0.42 * ease(1.4, 2.4) + 0.72 * ease(2.55, 3.15) - 0.30 * ease(3.9, 4.6)
}

/// Where the ball is: along the green, and to the side. It always lips out.
fn putt(t: f32) -> (f32, f32) {
    let t = (t % PUTT - STRUCK).max(0.0);
    let far = 5.05 * (1.0 - (1.0 - (t / 2.2).min(1.0)).powi(2));
    let late = ((far - 4.55) / 0.5).clamp(0.0, 1.0);
    (far, late * late * 0.42)
}

/// Everything here belongs to the course, so it is marked with `tag`.
pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    let mut thing = |commands: &mut Commands, mesh: Mesh, place: Transform, s: Option<f32>, how: How| {
        commands.spawn((tag.clone(), Mesh3d(meshes.add(mesh)), MeshMaterial3d(ink.clone()), place, Moves { s, how })).id()
    };
    // Cars that can't sit still, noses to the road, behind the barricades and out in
    // front of the garage.
    let wheels = rolling();
    for (i, (x, s, turn, hard)) in [
        (19.6, 1196.6, FRAC_PI_2, 1.0), (19.6, 1203.4, FRAC_PI_2, 0.8),
        (19.6, 2126.8, FRAC_PI_2, 0.9), (-19.6, 2133.0, -FRAC_PI_2, 1.0),
        (-19.4, 2556.6, -FRAC_PI_2, 1.0), (-19.4, 2563.4, -FRAC_PI_2, 1.0),
        (15.9, 2595.0, 0.0, 1.0), (15.9, 2603.5, 0.0, 0.8), (19.8, 253.0, FRAC_PI_2, 0.9),
    ].into_iter().enumerate() {
        let home = stand(x, if (x.abs() - 15.9).abs() < 0.1 { 0.14 } else { 0.0 }, s, turn);
        let phase = i as f32 * 3.7;
        thing(commands, wheels.build(), home, Some(s), How::Hop { home, phase, hard: 0.0 });
        thing(commands, riding(CANDY[i % 6], i as u32).build(), home, Some(s), How::Hop { home, phase, hard });
    }
    // The boombox, on the end of the trailer.
    let green = stand(GREEN.0, GREEN_HIGH + 0.02, GREEN.1, 0.0);
    let home = green * Transform::from_xyz(0.3, 0.0, 4.7).with_rotation(Quat::from_rotation_y(-FRAC_PI_2)).with_scale(Vec3::splat(1.25));
    thing(commands, boombox().build(), home, Some(GREEN.1), How::Thump { home });
    // The boss putts along the trailer, back to the garage, face to the street. Its
    // own x runs towards the hole.
    let base = green * Transform::from_xyz(0.95, 0.0, 1.3).with_rotation(Quat::from_rotation_y(FRAC_PI_2));
    let mut club = Shape::new();
    club.rod(v(0.0, -0.26, -0.24), v(0.0, -1.10, -0.60), 0.016, 6, GOLD);
    club.rod(v(0.0, -0.26, -0.24), v(0.0, -0.52, -0.35), 0.026, 6, DARK);
    club.glowing().cube(v(0.0, -1.105, -0.63), v(0.045, 0.07, 0.20), GOLD).lit();
    thing(commands, club.build(), base, Some(GREEN.1), How::Putter { base });
    let mut ball = Shape::new();
    ball.glowing().sphere(Vec3::ZERO, Vec3::splat(0.055), (6, 9), |_, _| PAINT);
    thing(commands, ball.build(), base, Some(GREEN.1), How::Putt { base });

    // Freeway traffic: lights going somewhere better.
    let deck = &ROAD.decks()[0];
    let flowing: Vec<Mesh> = (0..4).map(|i| bodywork::saloon([0xC9C2D6, 0x5C8FB8, 0xE0B074, 0x7C8A78][i], i as u32 % 3, i as u32).build()).collect();
    let middle = stand(0.0, deck.top, (deck.from + deck.to) / 2.0, -FRAC_PI_2);
    for i in 0..14 {
        let way = if i % 2 == 0 { 1.0 } else { -1.0 };
        let lane = way * (4.0 + (i / 2 % 3) as f32 * 3.8);
        let how = How::Flow { middle, lane, speed: way * (19.0 + (i / 2 % 3) as f32 * 3.0), phase: i as f32 * 0.137 };
        thing(commands, flowing[i % 4].clone(), middle, Some(1577.0), how);
    }

    // The helicopter, with a light it can't keep still.
    let craft = commands.spawn((
        tag.clone(), Mesh3d(meshes.add(helicopter().build())), MeshMaterial3d(ink.clone()), Transform::default(),
        NoFrustumCulling, Moves { s: None, how: How::Helicopter },
    )).id();
    let mut blades = Shape::new();
    for i in 0..4 {
        let mut one = Shape::new();
        one.cube(v(2.4, 0.0, 0.0), v(4.6, 0.04, 0.24), DARK);
        blades.add(&one, Transform::from_rotation(Quat::from_rotation_y(i as f32 * FRAC_PI_2)));
    }
    commands.spawn((
        Mesh3d(meshes.add(blades.build())), MeshMaterial3d(ink.clone()), Transform::from_xyz(0.0, 1.75, 0.0),
        Moves { s: None, how: How::Rotor }, ChildOf(craft),
    ));
    let glow = |alpha: f32| StandardMaterial {
        base_color: Color::srgba(1.0, 0.94, 0.74, alpha),
        unlit: true,
        fog_enabled: false,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        ..default()
    };
    let cone = Cone { radius: 1.0, height: 1.0 }.mesh().resolution(28).build();
    let beam = commands.spawn((
        tag.clone(), Mesh3d(meshes.add(cone)), Transform::default(),
        NotShadowCaster, NoFrustumCulling, Moves { s: None, how: How::Beam },
    )).id();
    commands.queue(move |world: &mut bevy::prelude::World| {
        let air = world.resource_mut::<Assets<StandardMaterial>>().add(glow(0.05));
        if let Ok(mut beam) = world.get_entity_mut(beam) {
            beam.insert(MeshMaterial3d(air));
        }
    });

    // The ones who move. They hang from places of their own.
    let dancer = |commands: &mut Commands, meshes: &mut Assets<Mesh>, who: &Character, place: Transform, s: f32, how: How| {
        let spot = commands.spawn((tag.clone(), place, Visibility::default())).id();
        let person = rig::spawn(commands, meshes, ink, who, spot, 0, None, false);
        commands.entity(person).insert(Moves { s: Some(s), how });
    };
    dancer(commands, meshes, &Character::from_text(BOSS), base, GREEN.1, How::Boss);
    let on_green = |x: f32, z: f32, turn: f32| green * Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(turn));
    let steps: [fn(f32) -> Pose; 4] = [rig::sprinkler, rig::fist_pump, rig::slow_clap, rig::wave];
    for (i, (place, s, step)) in [
        (on_green(-0.3, 3.2, FRAC_PI_2 + 0.4), GREEN.1, 2),
        (on_green(0.9, -4.7, PI - 0.3), GREEN.1, 2),
        (stand(17.0, 0.14, 2574.0, FRAC_PI_2), 2574.0, 0),
        (stand(16.2, 0.14, 2576.0, FRAC_PI_2 + 0.4), 2576.0, 1),
        (stand(-16.6, 0.14, 2549.0, -FRAC_PI_2), 2549.0, 3),
        (stand(17.4, 0.14, 1187.0, FRAC_PI_2), 1187.0, 1),
        (stand(-17.0, 0.14, 2143.0, -FRAC_PI_2), 2143.0, 0),
    ].into_iter().enumerate() {
        dancer(commands, meshes, &crew(i + 4), place, s, How::Dance { step: steps[step], phase: i as f32 * 0.9 });
    }
}

fn helicopter() -> Shape {
    let mut m = Shape::new();
    let paint = 0x34417A;
    m.sphere(v(0.0, 0.6, -0.4), v(0.95, 0.95, 1.7), (10, 14), |_, _| paint);
    m.surface(Surface::Glass).sphere(v(0.0, 0.72, -1.0), v(0.82, 0.74, 1.25), (9, 14), |_, _| 0x7FA6C8).lit();
    m.rod(v(0.0, 0.85, 0.9), v(0.0, 1.15, 5.2), 0.20, 8, paint);
    m.cube(v(0.0, 1.6, 5.3), v(0.08, 1.3, 0.6), CREAM);
    m.cube(v(0.0, 1.55, -0.1), v(0.3, 0.5, 0.9), paint);
    for side in [-1.0, 1.0] {
        m.rod(v(side * 0.95, -0.75, -1.6), v(side * 0.95, -0.75, 1.3), 0.05, 5, STEEL);
        for z in [-0.9, 0.6] {
            m.rod(v(side * 0.95, -0.75, z), v(side * 0.55, 0.0, z), 0.04, 5, STEEL);
        }
    }
    m.lathe(v(0.0, -0.75, -1.5), &[(0.2, 0.0), (0.3, 0.3), (0.0, 0.34)], 10, |_| DARK);
    m.glowing().sphere(v(0.0, -0.76, -1.5), v(0.2, 0.06, 0.2), (4, 10), |_, _| WARM);
    m.sphere(v(0.0, 1.0, 5.65), Vec3::splat(0.1), (4, 6), |_, _| AMBER).lit();
    m
}

/// Where the helicopter is, and what it looks at.
fn flight(game: &Game, t: f32) -> (Vec3, Vec3) {
    let s = (game.world.car.s + 95.0).clamp(-100.0, 3200.0);
    let hover = at(ROAD, 34.0 + (t * 0.31).sin() * 16.0, 40.0 + (t * 0.5).sin() * 2.5, s + 25.0 + (t * 0.23).sin() * 18.0);
    // The pilot follows whatever looks interesting, late.
    let spot = at(ROAD, (t * 0.47).sin() * 17.0, 0.0, s + (t * 0.29).sin() * 42.0);
    (hover, spot)
}

pub fn animate(time: Res<Time>, game: Res<Game>, eye: Single<&Transform, (With<Eye>, Without<Moves>)>, mut things: Query<(&Moves, &mut Transform, Option<&mut Person>)>) {
    if game.paused || game.world.road != ROAD {
        return;
    }
    let now = time.elapsed_secs();
    for (it, mut place, person) in &mut things {
        // Nobody performs without an audience.
        if it.s.is_some_and(|s| at(ROAD, 0.0, 0.0, s).distance_squared(eye.translation) > 400.0 * 400.0) {
            continue;
        }
        match it.how {
            How::Hop { ref home, phase, hard } if hard > 0.0 => *place = hopped(home, now + phase * 10.0, hard),
            How::Hop { .. } => {}
            How::Dance { step, phase } => {
                if let Some(mut person) = person {
                    person.pose = step(now + phase);
                }
            }
            How::Boss => {
                if let Some(mut person) = person {
                    let frame = person.frame;
                    let mut pose = Pose::default();
                    pose.crouch(0.22);
                    let after = now % PUTT > 4.8;
                    pose.turn(Joint::Torso, Quat::from_rotation_x(if after { 0.0 } else { -0.30 }));
                    // Watches it go, then can't believe it.
                    let look = if now % PUTT > STRUCK { -0.9 } else { 0.0 };
                    let shake = if after { (now * 7.0).sin() * 0.25 } else { 0.0 };
                    pose.turn(Joint::Head, Quat::from_rotation_y(look + shake) * Quat::from_rotation_x(if after { 0.0 } else { -0.3 }));
                    let grip = Quat::from_rotation_z(swing(now));
                    for (side, down) in [(-1.0, 0.0), (1.0, 0.13)] {
                        pose.reach(&frame, side, PIVOT + grip * v(0.0, -0.30 - down, -0.26 - down * 0.42));
                    }
                    person.pose = pose;
                }
            }
            How::Putter { ref base } => {
                *place = *base * Transform::from_translation(PIVOT).with_rotation(Quat::from_rotation_z(swing(now)));
            }
            How::Putt { ref base } => {
                let (far, side) = putt(now);
                *place = *base * Transform::from_xyz(0.06 + far, 0.055, -0.72 - side);
            }
            How::Thump { ref home } => {
                let beat = (-(now * BEAT).fract() * 5.0).exp();
                *place = *home * Transform::from_scale(v(1.0 + beat * 0.05, 1.0 + beat * 0.09, 1.0 + beat * 0.05));
            }
            How::Flow { ref middle, lane, speed, phase } => {
                let along = (now * speed / (DECK * 2.0) + phase).rem_euclid(1.0) * DECK * 2.0 - DECK;
                let turn = if speed > 0.0 { 0.0 } else { PI };
                *place = *middle * Transform::from_xyz(lane, 0.0, -along).with_rotation(Quat::from_rotation_y(turn));
            }
            How::Helicopter => {
                let (from, to) = flight(&game, now);
                let way = (to - from).with_y(0.0);
                *place = Transform::from_translation(from).looking_to(way.normalize_or(Vec3::NEG_Z), Vec3::Y);
                place.rotate_local_x(-0.10);
            }
            How::Rotor => place.rotation = Quat::from_rotation_y(now * 23.0),
            How::Beam => {
                let (from, to) = flight(&game, now);
                let from = from - Vec3::Y * 0.8;
                // A little into the ground, so that the pool of light has no gap.
                let to = to + (to - from).normalize() * 1.5;
                let way = from - to;
                *place = Transform::from_translation((from + to) / 2.0)
                    .with_rotation(Quat::from_rotation_arc(Vec3::Y, way.normalize()))
                    .with_scale(v(6.5, way.length(), 6.5));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{HALF_ROAD, Mode};

    #[test]
    fn a_lowrider_fits_the_car_it_replaces() {
        let (w, h, l) = Kind::Car.size();
        for i in 0..STYLES {
            let (from, to) = lowrider(CANDY[i as usize], i).bounds();
            // The aerial and the mirrors don't count.
            assert!(to.x < w + 0.15 && from.x > -w - 0.15, "{from} {to}");
            assert!(to.z < l + 0.1 && from.z > -l - 0.1, "{from} {to}");
            assert!(to.y < h + 0.05, "{to}");
        }
    }

    #[test]
    fn the_club_goes_about_in_packs() {
        let world = World::with_mode(7, 80.0, Mode::Golf).with_road(ROAD);
        let cars = world.traffic.vehicles.iter().filter(|v| v.kind == Kind::Car).count();
        let mut club = Club::default();
        club.gather(&world);
        let ours = club.ours.iter().filter(|c| **c).count();
        println!("{ours} of {cars} cars are lowriders");
        assert!(ours * 10 > cars && ours * 2 < cars);
        club.gather(&World::with_mode(7, 80.0, Mode::Golf));
        assert!(club.is_empty());

        // Whoever takes a lowrider drives a lowrider, and any other car stays as it was.
        club.gather(&world);
        for i in 0..world.traffic.vehicles.len() {
            assert_eq!(ride(&world, i as u32).is_some(), club.has(i));
        }
    }

    #[test]
    fn the_club_only_minds_its_own_cars() {
        let mut minded = [0, 0];
        let start = World::with_mode(7, 80.0, Mode::Race).with_road(ROAD);
        let mut club = Club::default();
        club.gather(&start);
        for i in (0..start.traffic.vehicles.len()).step_by(3) {
            if start.traffic.vehicles[i].kind != Kind::Car || start.traffic.vehicles[i].speed < 0.0 {
                continue;
            }
            let mut w = World::with_mode(7, 80.0, Mode::Race).with_road(ROAD);
            let mut events = Vec::new();
            while w.phase != Phase::Playing {
                w.step(default(), &mut events);
            }
            // Straight into the back of it.
            let it = w.vehicle(i).unwrap();
            (w.car.x, w.car.s, w.car.speed) = (it.x, it.s - 8.0, 45.0);
            w.invulnerable = 0.0;
            for _ in 0..240 {
                events.clear();
                w.step(default(), &mut events);
                if events.iter().any(|e| offence(&w, &club, e).is_some()) {
                    minded[usize::from(club.has(i))] += 1;
                    break;
                }
            }
        }
        let [others, ours] = minded;
        println!("minded {ours} hits on lowriders and {others} on others");
        assert!(ours > 5 && others * 5 < ours, "{ours} {others}");
    }

    #[test]
    fn nobody_ever_sinks_the_putt() {
        let hole = Vec2::new(1.3 - HOLE_AT, 0.35);
        for i in 0..700 {
            let (far, side) = putt(i as f32 * 0.01);
            let ball = Vec2::new(0.06 + far, 0.95 - 0.72 - side);
            assert!(ball.distance(hole) > 0.12, "in at {far}");
        }
    }

    #[test]
    fn everyone_wears_what_exists() {
        for text in CREW.iter().chain([&BOSS]) {
            let full = Character::from_text(text).to_text();
            for piece in text.split("; ") {
                assert!(full.contains(piece), "{piece} in {full}");
            }
        }
        assert!(HALF_ROAD < GREEN.0 - 1.5);
    }
}
