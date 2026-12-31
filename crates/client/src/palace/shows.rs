//! What moves at Putt Palace. The things on the course are where the rules have them, at every step, so they
//! go right in a match and in a replay too. The rest is only for show and goes by the clock.

use std::collections::{HashMap, HashSet};

use bevy::light::NotShadowCaster;
use sim::{
    Event, Mode, Road,
    putt::{Motion, Mover, Pose},
};

use super::{
    ground::{LAWN, WATER},
    props::{PEAK, duck, edges, peak, pencil, stand, throne},
    *,
};
use crate::{
    film::Aside,
    Game,
    art::Ink,
    audio::GameEvent,
    clips::Cast,
    crowd,
    epic::puffs::{self, Puff, Puffs},
    net::{Session, view::Ghost},
    people::{folk::{GALLERY, clad}, rig::{self, Person}},
    scene::{CHROME, DARK, Draw, Eye, Ground},
    settings::Settings,
};

pub fn plugin(app: &mut App) {
    app.add_message::<Wonder>()
        .add_systems(Startup, veil)
        .add_systems(Update, (lights_up, speeds, darken, nearby, animate, gaze, quirks::act, slot::run, bath::run, see_through, cheer, party).after(Draw).before(puffs::Drawn).in_set(Cast));
}

/// Something of the rules: which hole, counted from 0, which of its movers, and whether it is thinned at the moment.
#[derive(Component)]
struct Works {
    hole: usize,
    mover: usize,
    thin: bool,
}

/// Words on a sign for those who read speeds this way.
#[derive(Component)]
struct Says(Units);

fn speeds(settings: Res<Settings>, mut all: Query<(&Says, &mut Visibility)>) {
    for (says, mut v) in &mut all {
        v.set_if_neq(if says.0 == settings.units { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// The flag in a cup, and how far it has been pulled out, 0..1.
#[derive(Component)]
struct Flag(usize, f32);

/// What people look at while they wait for the others.
#[derive(Component)]
struct Toy {
    home: Transform,
    act: Act,
    phase: f32,
}

#[derive(Clone, Copy)]
enum Act {
    /// Jumps on the spot, and is flat for a moment where it lands.
    Bounce,
    Rock,
    /// Turns like a wheel.
    Spin(f32),
    Bob,
    /// Up out of the ground for a while.
    Peek(f32),
    /// Along its own -z and back.
    Lurk(f32),
    /// The upper jaw of what lurks.
    Snap(f32),
    /// Falls this deep, again and again.
    Drip(f32),
    /// A jet of water that rises and falls.
    Jet,
    /// Fire, as high as this.
    Flame(f32),
    /// Up in the air, as slow as the wind.
    Float,
}

/// Somebody beside the cup of a hole.
#[derive(Component)]
struct Fan(u32);

/// Only there while the camera is no further away than this along the course: there are hundreds of these.
#[derive(Component)]
pub struct Within(pub f32);

pub const NEAR: f32 = 230.0;

/// What things are made of while they stand before the car or the ball.
#[derive(Resource)]
struct Veil(Handle<Ghost>);

/// And what beams of light are made of.
#[derive(Resource)]
struct Air(Handle<StandardMaterial>);

/// And water one sees through.
#[derive(Resource)]
pub struct Pool([Handle<StandardMaterial>; 2]);

/// Is made of that, or lies on top of it.
#[derive(Component)]
pub struct Clear(pub bool);

/// What looks out of an eye of the tunnel, and where the middle of that is.
#[derive(Component)]
struct Gaze(Vec3, usize);

fn veil(mut commands: Commands, mut ghosts: ResMut<Assets<Ghost>>, mut air: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(Veil(ghosts.add(Ghost::thinned(0.34))));
    commands.insert_resource(Pool([0.0, 40.0].map(|depth_bias| {
        air.add(StandardMaterial { base_color: Color::WHITE, unlit: true, alpha_mode: AlphaMode::Blend, cull_mode: None, depth_bias, ..default() })
    })));
    // The mesh says how bright it is where: less and less on the way up.
    commands.insert_resource(Air(air.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        fog_enabled: false,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        ..default()
    })));
}

// ----------------------------------------------------------------------- Shapes

/// A mover, exactly as large as the rules have it, around its middle.
fn works(mover: &Mover, i: usize) -> Shape {
    let mut m = Shape::new();
    let h = mover.half;
    let (x, y, z) = (h.x, h.y, h.s);
    match mover.motion {
        Motion::Mill { .. } => {
            // A lattice with cloth on one half. Its outer end is up.
            let cloth = BRIGHT[i % BRIGHT.len()];
            m.cube(Vec3::ZERO, v(0.3, y * 2.0 - 0.02, z * 2.0), TIMBER);
            for side in [-1.0, 1.0] {
                m.cube(v(side * (x - 0.08), 0.0, 0.0), v(0.16, y * 2.0, z * 1.6), WHITE);
            }
            let rows = (y * 2.0 / 0.95).round() as i32;
            for k in 0..=rows {
                let at = -y + 0.08 + (y * 2.0 - 0.16) * k as f32 / rows as f32;
                m.cube(v(0.0, at, 0.0), v(x * 2.0, 0.16, z * 1.6), WHITE);
            }
            for k in 0..rows {
                let (a, b) = (-y + y * 2.0 * k as f32 / rows as f32, -y + y * 2.0 * (k + 1) as f32 / rows as f32);
                let (a, b) = (a.max(0.02 - y), b.min(y - 0.02));
                // Each arm a little thicker than the last, as they cross in the middle.
                let thick = z * 0.5 + 0.02 * i as f32;
                m.cube(v(0.0, (a + b) / 2.0, 0.0), v(x * 2.0 - 0.1, b - a, thick), if k % 2 == 0 { cloth } else { CREAM });
            }
        }
        Motion::Slide { .. } => {
            // A die. Whoever hits it has lost.
            m.block((-y, y), (x, -z, z), (x, -z, z), WHITE);
            let dot = |m: &mut Shape, side: Quat, far: f32, a: f32, b: f32| {
                let mut it = Shape::new();
                it.disc(Vec3::ZERO, 0.17 * y.min(x).min(z) * 1.25, NAVY);
                m.add(&it, Transform::from_rotation(side) * Transform::from_xyz(a, b, far + 0.012));
            };
            let four = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)];
            for (turn, wide, far, spots) in [
                (Quat::IDENTITY, x, z, &[(0.0, 0.0), (-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)][..]),
                (Quat::from_rotation_y(PI), x, z, &[(-0.5, -0.5), (0.5, 0.5)][..]),
                (Quat::from_rotation_y(FRAC_PI_2), z, x, &four[..]),
                (Quat::from_rotation_y(-FRAC_PI_2), z, x, &[(0.0, 0.0), (-0.5, -0.5), (0.5, 0.5)][..]),
            ] {
                spots.iter().for_each(|&(a, b)| dot(&mut m, turn, far, a * wide, b * y));
            }
            let top = Quat::from_rotation_x(-FRAC_PI_2);
            [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.0), (0.5, 0.0), (-0.5, 0.5), (0.5, 0.5)].iter().for_each(|&(a, b)| dot(&mut m, top, y, a * x, b * z));
        }
        Motion::Lift { .. } => {
            // A portcullis with a warning on it.
            let n = (x * 2.0 / 0.9).round() as i32;
            for k in 0..=n {
                let at = -x + 0.12 + (x * 2.0 - 0.24) * k as f32 / n as f32;
                m.cube(v(at, 0.11, 0.0), v(0.24, y * 2.0 - 0.26, z * 1.5), 0x5A4F7C);
                m.block_at(at, (-y, -y + 0.3), (0.02, -0.02, 0.02), (0.12, -z * 0.75, z * 0.75), CHROME);
            }
            for k in 0..=3 {
                let at = -y + 0.5 + (y * 2.0 - 0.62) * k as f32 / 3.0;
                m.cube(v(0.0, at, 0.0), v(x * 2.0 + 0.02, 0.24, z * 2.0), 0x6B5F92);
            }
            m.cube(Vec3::ZERO, v(x * 1.1, 1.1, z * 2.0 + 0.06), LEMON);
            for turn in [0.0, PI] {
                let mut text = Shape::new();
                words(&mut text, "WAIT FOR IT", v(0.0, 0.0, z + 0.05), 0.62, x, NAVY);
                m.add(&text, Transform::from_rotation(Quat::from_rotation_y(turn)));
            }
        }
        Motion::Sweep { .. } => {
            // It points away from where it turns, and that is -z.
            let r = x.min(y);
            pencil(&mut m, v(0.0, 0.0, z), v(0.0, 0.0, -z), r * 1.08, LEMON);
            for side in [0.0, PI] {
                let mut text = Shape::new();
                words(&mut text, "PUTT PALACE  HB", Vec3::ZERO, r * 0.95, z * 1.1, NAVY);
                let turn = Quat::from_rotation_y(side) * Quat::from_rotation_y(FRAC_PI_2);
                m.add(&text, Transform::from_rotation(turn) * Transform::from_xyz(0.0, 0.0, r * 1.09));
            }
        }
    }
    m
}

const POLE: f32 = 10.5;
/// Pieces of cloth in a flag, and how long each is.
const FOLDS: usize = 6;
const FOLD: f32 = 0.85;

/// Stands in the cup, and has a propeller on its head for when somebody comes: see `Flag`.
fn flag(i: usize) -> Shape {
    let mut m = Shape::new();
    for k in 0..9 {
        let y = POLE * k as f32 / 9.0;
        m.rod(Vec3::Y * y, Vec3::Y * (y + POLE / 9.0), 0.13, 7, if k % 2 == 0 { WHITE } else { TANGERINE });
    }
    // The number on a plate, to be read from both sides.
    for turn in [0.0, PI] {
        let mut it = Shape::new();
        it.glowing();
        it.disc(v(0.0, 0.0, 0.16), 1.3, NAVY).disc(v(0.0, 0.0, 0.18), 1.12, WHITE);
        words(&mut it, &(i + 1).to_string(), v(0.0, 0.0, 0.2), 2.0, 1.5, NAVY);
        m.add(&it, Transform::from_xyz(0.0, POLE - 1.3, 0.0).with_rotation(Quat::from_rotation_y(turn)));
    }
    m.lit();
    m.sphere(Vec3::Y * POLE, v(0.5, 0.42, 0.5), (5, 10), |_, k| [AQUA, WHITE][k % 2]);
    m
}

/// One piece of the cloth. It gets narrower towards its end.
fn fold(k: usize) -> Shape {
    let mut m = Shape::new();
    let half = |k: usize| 1.65 * (1.0 - k as f32 / FOLDS as f32);
    let (a, b) = (half(k), half(k + 1));
    let color = if k % 2 == 0 { LEMON } else { 0xFFC02E };
    let q = [v(0.0, -a, 0.0), v(FOLD, -b, 0.0), v(FOLD, b, 0.0), v(0.0, a, 0.0)];
    m.glowing();
    super::ground::face(&mut m, q, Vec3::Z, color);
    super::ground::face(&mut m, q, Vec3::NEG_Z, color);
    m
}

/// A piece of cloth in the wind, counted from the pole.
#[derive(Component)]
struct Cloth(usize);

#[derive(Component)]
struct Propeller;

/// A beam into the night sky from beside the palace, and which one.
#[derive(Component)]
struct Beam(usize);

fn propeller() -> Shape {
    let mut m = Shape::new();
    m.rod(Vec3::ZERO, Vec3::Y * 0.4, 0.06, 5, NAVY);
    for (side, color) in [(-1.0, TANGERINE), (1.0, LEMON)] {
        m.cube(v(side * 0.75, 0.4, 0.0), v(1.3, 0.07, 0.3), color);
    }
    m
}

fn piggy() -> Shape {
    let mut m = Shape::new();
    // Gold, as pink is taken.
    let (gold, dark) = (0xF2BE35, 0xD99A25);
    m.blob(v(0.0, 2.5, 0.0), v(1.9, 1.75, 2.3), 0.0, 1, gold);
    m.rod(v(0.0, 2.6, 2.0), v(0.0, 2.6, 2.75), 0.72, 12, dark);
    m.disc(v(0.0, 2.6, 2.76), 0.7, gold);
    for x in [-1.0, 1.0] {
        m.disc(v(x * 0.26, 2.6, 2.78), 0.15, DARK);
        m.sphere(v(x * 0.85, 3.3, 1.75), Vec3::splat(0.17), (4, 6), |_, _| DARK);
        m.block_at(x * 1.0, (3.75, 4.7), (0.45, 0.6, 1.0), (0.05, 0.7, 0.9), dark);
        for z in [-1.2, 1.2] {
            m.rod(v(x * 0.95, 0.0, z), v(x * 0.95, 1.7, z), 0.42, 9, dark);
        }
    }
    m.cube(v(0.0, 4.24, 0.0), v(0.22, 0.08, 1.3), DARK);
    // Somebody has saved up for a new ball.
    let mut coin = Shape::new();
    coin.rod(v(-0.07, 0.0, 0.0), v(0.07, 0.0, 0.0), 0.85, 16, 0xFFDF7A);
    m.add(&coin, Transform::from_xyz(0.0, 4.75, 0.0));
    m
}

fn pinwheel(color: Rgb) -> Shape {
    let mut m = Shape::new();
    for k in 0..4 {
        let turn = Quat::from_rotation_z(k as f32 * FRAC_PI_2);
        let [a, b, c, d] = [v(0.0, 0.0, 0.0), v(1.7, 0.0, 0.0), v(1.5, 1.05, 0.25), v(0.4, 0.5, 0.35)].map(|p| turn * p);
        m.quad(a, b, c, d, color).quad(d, c, b, a, WHITE);
    }
    m.sphere(v(0.0, 0.0, 0.2), Vec3::splat(0.22), (5, 8), |_, _| LEMON);
    m
}

/// A mole with glasses, who wants to know why it rains balls.
fn mole() -> Shape {
    let mut m = Shape::new();
    let fur = 0x6A5468;
    m.blob(v(0.0, 0.9, 0.0), v(0.95, 1.5, 0.9), 0.0, 1, fur);
    m.blob(v(0.0, 1.55, 0.75), v(0.42, 0.34, 0.5), 0.0, 2, 0x86708A);
    m.sphere(v(0.0, 1.66, 1.24), Vec3::splat(0.17), (5, 8), |_, _| 0xF2A58C);
    for x in [-1.0, 1.0] {
        m.disc(v(x * 0.38, 1.92, 0.86), 0.27, WHITE);
        m.disc(v(x * 0.38, 1.92, 0.88), 0.11, DARK);
        m.ring(v(x * 0.38, 1.92, 0.9), 0.32, 0.07, LEMON);
        m.sphere(v(x * 0.85, 0.95, 0.55), v(0.3, 0.2, 0.36), (4, 7), |_, _| 0xF2A58C);
    }
    // The hard hat of somebody who learned.
    m.sphere(v(0.0, 2.2, -0.05), v(0.85, 0.52, 0.85), (6, 12), |_, _| LEMON);
    m.column(v(0.0, 2.14, 0.0), 0.08, (1.05, 1.05), 14, LEMON);
    m
}

const CROC: Rgb = 0x5E9E3E;

fn croc_body() -> Shape {
    let mut m = Shape::new();
    m.blob(v(0.0, 0.0, 1.6), v(0.75, 0.42, 1.9), 0.0, 1, CROC);
    m.block_at(0.0, (-0.25, 0.0), (0.5, -2.4, 0.3), (0.45, -2.3, 0.3), 0xF3E3C8);
    for k in 0..6 {
        let z = 0.4 + k as f32 * 0.5;
        m.block_at(0.0, (0.3, 0.72), (0.16, z - 0.2, z + 0.2), (0.01, z, z + 0.02), 0x3F7A34);
    }
    for k in 0..5 {
        for x in [-0.36, 0.36] {
            m.column(v(x, 0.0, -2.1 + k as f32 * 0.42), 0.2, (0.08, 0.0), 4, WHITE);
        }
    }
    m
}

fn croc_jaw() -> Shape {
    let mut m = Shape::new();
    m.block_at(0.0, (0.05, 0.38), (0.5, -2.5, 0.2), (0.3, -2.3, 0.1), CROC);
    for x in [-0.32, 0.32] {
        m.sphere(v(x, 0.5, -0.1), Vec3::splat(0.25), (6, 8), |_, _| WHITE);
        m.sphere(v(x * 1.1, 0.55, -0.3), Vec3::splat(0.11), (4, 6), |_, _| DARK);
        m.sphere(v(x * 0.5, 0.36, -2.25), Vec3::splat(0.1), (4, 6), |_, _| 0x3F7A34);
    }
    m
}

// --------------------------------------------------------------------- Places

/// Which side of a cup has less lawn between it and the edge, and where that edge is.
fn beside(hole: &Hole) -> (f32, f32) {
    let (left, right) = edges(hole, hole.cup.1);
    if hole.cup.0 - left < right - hole.cup.0 { (-1.0, left) } else { (1.0, right) }
}

/// A place on the lawn next to a cup: how far out from the wall, and further on from the cup.
pub fn by_cup(hole: &Hole, out: f32, on: f32, near: bool) -> Vec3 {
    let (side, _) = beside(hole);
    let side = if near { side } else { -side };
    let (left, right) = edges(hole, hole.cup.1 + on);
    at(if side < 0.0 { left - out } else { right + out }, LAWN, hole.cup.1 + on)
}

/// Turned so that +z looks at something, level.
pub fn towards(from: Vec3, to: Vec3) -> Transform {
    let d = to - from;
    Transform::from_translation(from).with_rotation(Quat::from_rotation_y(d.x.atan2(d.z)))
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    around(commands, meshes, ink, &tag);
    quirks::liven(commands, meshes, ink, &tag);
    slot::liven(commands, meshes, ink, &tag);
    bath::liven(commands, meshes, ink, &tag);
    // Advice with a speed in it, for either kind of player.
    for hole in putt::holes().iter().filter(|hole| tee::has_speed(hole)) {
        for units in [Units::Standard, Units::Metric] {
            let mut m = Shape::new();
            tee::advice(&mut m, hole, units);
            commands.spawn((tag.clone(), Mesh3d(meshes.add(m.build())), MeshMaterial3d(ink.clone()), super::props::sign_at(hole), Visibility::Hidden, NotShadowCaster, Says(units)));
        }
    }
    // Three who came to watch. They go along from hole to hole.
    for k in 0..3 {
        let spot = commands.spawn((tag.clone(), Transform::default(), Visibility::default(), Fan(k))).id();
        let person = rig::spawn(commands, ink, &clad(k as usize * 7 + 1, &GALLERY), spot, 0, None, None, true);
        commands.entity(person).insert(Fan(k));
    }
    let fire = meshes.add(flame().build());
    let propeller = meshes.add(propeller().build());
    let folds: Vec<_> = (0..FOLDS).map(|k| meshes.add(fold(k).build())).collect();
    let jet = {
        let mut m = Shape::new();
        m.glowing();
        m.lathe(Vec3::ZERO, &[(0.0, 0.0), (0.16, 0.0), (0.12, 0.7), (0.3, 0.9), (0.2, 1.0), (0.0, 0.94)], 8, |k| if k % 2 == 0 { 0xE4FBFF } else { 0xA9E4F2 });
        meshes.add(m.build())
    };
    for (i, hole) in putt::holes().iter().enumerate() {
        for (k, mover) in hole.movers.iter().enumerate() {
            let mesh = meshes.add(works(mover, k).build());
            commands.spawn((tag.clone(), Mesh3d(mesh), MeshMaterial3d(ink.clone()), posed(mover.pose(0)), Works { hole: i, mover: k, thin: false }));
        }
        let mut air = Shape::new();
        super::props::strings(&mut Shape::new(), &mut air, hole);
        commands.spawn((tag.clone(), Mesh3d(meshes.add(air.build())), MeshMaterial3d(ink.clone()), Transform::default(), NotShadowCaster));
        for p in &hole.pits {
            let mut m = Shape::new();
            m.lit().floor((p.x.0, p.x.1), (-p.s.1, -p.s.0), WATER, super::ground::DEEP);
            commands.spawn((tag.clone(), Mesh3d(meshes.add(pool(&m, |_| 0.72))), Transform::default(), Visibility::default(), NotShadowCaster, Clear(false)));
        }
        let (x, s) = hole.cup;
        let cup = at(x, hole.floor(x, s), s);
        let mut pole = commands.spawn((tag.clone(), Mesh3d(meshes.add(flag(i).build())), MeshMaterial3d(ink.clone()), Transform::from_translation(cup), Flag(i, 0.0), Within(NEAR)))
            .with_child((Mesh3d(propeller.clone()), MeshMaterial3d(ink.clone()), Transform::from_xyz(0.0, POLE + 0.35, 0.0), NotShadowCaster, Propeller))
            .id();
        for (k, mesh) in folds.iter().enumerate() {
            let place = if k == 0 { v(0.12, POLE - 4.4, 0.0) } else { v(FOLD, 0.0, 0.0) };
            let it = (Mesh3d(mesh.clone()), MeshMaterial3d(ink.clone()), Transform::from_translation(place), Cloth(k), ChildOf(pole));
            pole = commands.spawn(it).id();
        }
        for (roof, side) in hole.roofs.iter().flat_map(|r| [(r, -1.0), (r, 1.0)]) {
            let mut m = Shape::new();
            m.sphere(v(0.0, 0.0, 1.32), v(0.75, 0.75, 0.55), (7, 12), |_, _| SKY_BLUE);
            m.sphere(v(0.0, 0.0, 1.68), v(0.38, 0.38, 0.3), (6, 10), |_, _| DARK);
            m.sphere(v(0.16, 0.2, 1.93), Vec3::splat(0.1), (4, 6), |_, _| WHITE);
            let c = super::props::eye(roof, side);
            commands.spawn((tag.clone(), Mesh3d(meshes.add(m.build())), MeshMaterial3d(ink.clone()), Transform::from_translation(c), Gaze(c, i)));
        }
        let mut toy = |shape: Shape, home: Transform, act: Act, phase: f32| {
            commands.spawn((tag.clone(), Mesh3d(meshes.add(shape.build())), MeshMaterial3d(ink.clone()), home, Toy { home, act, phase }, Within(NEAR)));
        };
        match theme(hole) {
            Theme::Plain => {
                let mut ball = Shape::new();
                ball.sphere(Vec3::Y * 1.2, Vec3::splat(1.2), (9, 16), |a, b| if (a + b) % 2 == 0 { WHITE } else { 0xE6E2D6 });
                toy(ball, Transform::from_translation(by_cup(hole, 4.0, 1.0, true)), Act::Bounce, 0.0);
            }
            Theme::Bank => toy(piggy(), towards(by_cup(hole, 4.4, 0.0, true), cup), Act::Rock, 0.0),
            Theme::Mill => {
                for k in 0..3 {
                    let foot = by_cup(hole, 3.0 + (k % 2) as f32 * 1.4, -4.0 + k as f32 * 4.0, true);
                    let high = 3.4 + k as f32 * 0.7;
                    let home = towards(foot + Vec3::Y * high, cup.with_y(foot.y + high));
                    toy(pinwheel(BRIGHT[k as usize]), home, Act::Spin(1.6 + k as f32 * 0.5), k as f32);
                    let mut stick = Shape::new();
                    stick.rod(Vec3::ZERO, Vec3::Y * high, 0.09, 6, WHITE);
                    toy(stick, Transform::from_translation(foot), Act::Spin(0.0), 0.0);
                }
            }
            Theme::Gap => {
                let Some(pit) = hole.pits.first() else { continue };
                for (k, (x, y)) in super::props::lips(hole).into_iter().enumerate() {
                    let home = Transform::from_translation(at(x, y + 0.6, pit.s.0 - 0.6));
                    toy(flame(), home, Act::Flame(3.4), k as f32 * 1.3);
                }
                for k in 0..4 {
                    let mut m = Shape::new();
                    duck(&mut m, 0.62 + 0.12 * (k % 3) as f32);
                    let x = pit.x.0 + (k as f32 + 0.6) / 4.2 * (pit.x.1 - pit.x.0);
                    let s = pit.s.0 + (0.3 + 0.4 * rand(k, 91)) * (pit.s.1 - pit.s.0);
                    toy(m, stand(x, WATER, s, rand(k, 92) * TAU), Act::Bob, k as f32 * 1.7);
                }
            }
            Theme::Tunnel => {
                for k in 0..3 {
                    let foot = by_cup(hole, 3.2 + (k % 2) as f32 * 1.8, -4.0 + k as f32 * 3.6, true);
                    let mut hill = Shape::new();
                    hill.lathe(Vec3::ZERO, &[(1.7, -0.1), (1.3, 0.45), (1.0, 0.55), (0.9, 0.2), (0.0, 0.1)], 11, |k| if k < 2 { 0x8A6248 } else { 0x4A3440 });
                    toy(hill, Transform::from_translation(foot), Act::Spin(0.0), 0.0);
                    toy(mole(), towards(foot, cup), Act::Peek(3.1), k as f32 * 1.9);
                }
            }
            Theme::Casino => {
                for (k, pit) in hole.pits.iter().enumerate() {
                    // As far as there is water for it.
                    let far = (pit.s.1 - pit.s.0 - 7.0).max(0.0);
                    let home = stand((pit.x.0 + pit.x.1) / 2.0, WATER + 0.05, pit.s.0 + 3.0, 0.0);
                    toy(croc_body(), home, Act::Lurk(far), k as f32 * 3.0);
                    toy(croc_jaw(), home, Act::Snap(far), k as f32 * 3.0);
                }
            }
            Theme::Bath => {
                let mut drop = Shape::new();
                drop.glowing().lathe(Vec3::ZERO, &[(0.0, -0.45), (0.34, -0.3), (0.42, 0.0), (0.2, 0.45), (0.0, 0.8)], 9, |_| 0xA9E4F2);
                // Out of the tap in `props`.
                let end = super::props::spout(hole);
                toy(drop, Transform::from_translation(end), Act::Drip(end.y - floor(end.x, -end.z)), 0.0);
                let mut m = Shape::new();
                duck(&mut m, 1.9);
                let place = by_cup(hole, 6.0, -5.0, true);
                toy(m, towards(place + Vec3::Y * 0.4, cup), Act::Rock, 0.4);
            }
            Theme::Castle => {
                // Fires on both sides of the way to the gate, but none before the sign.
                for k in [0, 2, 3, 4, 5] {
                    let s = hole.tee.1 + 6.0 + (k / 2) as f32 * 8.0;
                    let (left, right) = edges(hole, s);
                    let x = if k % 2 == 0 { left - 2.6 } else { right + 2.6 };
                    let mut bowl = Shape::new();
                    bowl.lathe(Vec3::ZERO, &[(0.7, 0.0), (0.25, 0.5), (0.25, 1.9), (1.0, 2.7), (0.8, 2.7), (0.0, 2.3)], 10, |k| if k < 3 { LEMON } else { 0x6B57AC });
                    commands.spawn((tag.clone(), Mesh3d(meshes.add(bowl.build())), MeshMaterial3d(ink.clone()), Transform::from_translation(at(x, LAWN, s))));
                    let home = Transform::from_translation(at(x, LAWN + 2.4, s));
                    let burns = Toy { home, act: Act::Flame(2.5), phase: k as f32 * 1.3 };
                    commands.spawn((tag.clone(), Mesh3d(fire.clone()), MeshMaterial3d(ink.clone()), home, NotShadowCaster, burns, Within(NEAR)));
                }
                for k in 0..6 {
                    let near = k % 2 == 0;
                    let place = by_cup(hole, 1.7, 1.5 + (k / 2) as f32 * 2.4, near);
                    commands.spawn((tag.clone(), Mesh3d(jet.clone()), MeshMaterial3d(ink.clone()), Transform::from_translation(place), NotShadowCaster, Toy { home: Transform::from_translation(place), act: Act::Jet, phase: k as f32 * 0.8 }, Within(NEAR)));
                }
            }
            Theme::Volcano => {}
        }
    }
    let cone = meshes.add(beam());
    for k in 0..4 {
        let home = throne() * Transform::from_xyz([-64.0, -30.0, 30.0, 64.0][k], 4.0, -14.0);
        // They get their material from `lights_up`, as only that knows it.
        commands.spawn((tag.clone(), Mesh3d(cone.clone()), Transform::from_translation(home.translation), Visibility::Hidden, NotShadowCaster, Beam(k)));
    }
}

/// A cone of light upwards that fades out.
fn beam() -> Mesh {
    use bevy::{asset::RenderAssetUsages, mesh::{Indices, PrimitiveTopology}};
    const SIDES: u32 = 20;
    const RINGS: u32 = 8;
    let (mut at, mut colors, mut faces) = (Vec::new(), Vec::new(), Vec::new());
    // Two, one in the other, so it is brighter in the middle.
    for thin in [1.0, 0.55] {
        let first = at.len() as u32;
        for ring in 0..=RINGS {
            let t = ring as f32 / RINGS as f32;
            for k in 0..=SIDES {
                let (sin, cos) = (k as f32 / SIDES as f32 * TAU).sin_cos();
                let r = (1.4 + 11.0 * t) * thin;
                at.push([cos * r, 190.0 * t, sin * r]);
                colors.push([1.0, 0.86, 0.55, 0.11 * (1.0 - t).powf(1.4)]);
            }
        }
        for ring in 0..RINGS {
            for k in 0..SIDES {
                let a = first + ring * (SIDES + 1) + k;
                faces.extend([a, a + 1, a + SIDES + 2, a, a + SIDES + 2, a + SIDES + 1]);
            }
        }
    }
    let normals = vec![[0.0, 1.0, 0.0]; at.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(faces))
}

/// A golf ball that somebody hangs a basket from.
fn balloon(colors: [Rgb; 2]) -> Shape {
    let mut m = Shape::new();
    m.sphere(Vec3::Y * 9.0, v(5.2, 5.6, 5.2), (10, 16), |a, b| if a == 4 || a == 5 { WHITE } else { colors[b / 2 % 2] });
    m.lathe(Vec3::Y * 2.6, &[(1.1, 0.0), (2.6, 1.8)], 12, |_| colors[0]);
    m.block((-1.4, 0.2), (0.95, -0.95, 0.95), (1.1, -1.1, 1.1), TIMBER);
    m.cube(Vec3::Y * 0.25, v(2.4, 0.2, 2.4), CREAM);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        m.rod(v(x, 0.2, z), v(x, 2.8, z), 0.05, 4, DARK);
    }
    m
}

/// What is in the air over the park and out on the water.
fn around(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: &Ground) {
    use crate::place::{Drift, gull, sailboat};
    let gull = meshes.add(gull().build());
    let mut k = 0;
    for (i, hole) in putt::holes().iter().enumerate() {
        let long = hole.to - hole.from;
        for _ in 0..3 {
            let s = hole.from + rand(k, 301) * long + 20.0;
            let middle = at(-30.0 - rand(k, 302) * 55.0, 11.0 + rand(k, 303) * 11.0, s);
            let drift = Drift::Glide { middle, wide: 9.0 + rand(k, 304) * 14.0, phase: k as f32 * 2.1 };
            commands.spawn((tag.clone(), Mesh3d(gull.clone()), MeshMaterial3d(ink.clone()), Transform::default(), NotShadowCaster, drift));
            k += 1;
        }
        let mut m = Shape::new();
        sailboat(&mut m, any(&BRIGHT, rand(i as i32, 305)));
        let home = stand(-150.0 - rand(i as i32, 306) * 130.0, -3.1, hole.from + long * 0.9, rand(i as i32, 307) * TAU).with_scale(Vec3::splat(2.0));
        let drift = Drift::Bob { home, phase: i as f32 };
        commands.spawn((tag.clone(), Mesh3d(meshes.add(m.build())), MeshMaterial3d(ink.clone()), home, NotShadowCaster, drift));
        // Not before the moon and the beams.
        if i + 3 < HOLES {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let home = stand(side * (46.0 + 14.0 * rand(i as i32, 308)), 27.0 + 9.0 * rand(i as i32, 309), hole.to + 25.0, 0.0);
            let look = style(hole).trim;
            let toy = Toy { home, act: Act::Float, phase: i as f32 * 9.0 };
            commands.spawn((tag.clone(), Mesh3d(meshes.add(balloon([look[0], CREAM]).build())), MeshMaterial3d(ink.clone()), home, NotShadowCaster, toy));
        }
    }
}

/// A flame one meter high.
fn flame() -> Shape {
    let mut m = Shape::new();
    m.glowing();
    m.lathe(Vec3::ZERO, &[(0.0, 0.0), (0.55, 0.12), (0.62, 0.3), (0.3, 0.68), (0.0, 1.0)], 7, |k| [0xFFE08A, 0xFFC94A, 0xF9A13A, 0xF27A2E][k.min(3)]);
    m
}

fn lights_up(mut commands: Commands, air: Res<Air>, pool: Res<Pool>, beams: Query<Entity, Added<Beam>>, water: Query<(Entity, &Clear), Added<Clear>>) {
    for (e, it) in beams.iter().map(|e| (e, &air.0)).chain(water.iter().map(|(e, it)| (e, &pool.0[usize::from(it.0)]))) {
        commands.entity(e).insert(MeshMaterial3d(it.clone()));
    }
}

/// A mesh for `Clear`: how solid it is at each place.
pub fn pool(shape: &Shape, solid: impl Fn(Vec3) -> f32) -> Mesh {
    use bevy::mesh::VertexAttributeValues;
    let mut mesh = shape.build();
    let places: Vec<Vec3> = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(all)) => all.iter().map(|&p| p.into()).collect(),
        _ => Vec::new(),
    };
    if let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR) {
        colors.iter_mut().zip(places).for_each(|(c, p)| c[3] = solid(p));
    }
    mesh
}

/// It has no light of its own, and gets as dark as the evening.
fn darken(game: Res<Game>, pool: Res<Pool>, mut all: ResMut<Assets<StandardMaterial>>, mut last: Local<Option<usize>>) {
    let now = (game.world.road == Road::PuttPalace).then(|| hour(&game.world));
    if now != *last && let Some(hole) = now {
        let p = look(hole).palette;
        let c = (p.light * 0.75 + p.shade * 0.25).truncate();
        for of in &pool.0 {
            if let Some(mut it) = all.get_mut(of) {
                it.base_color = Color::linear_rgb(c.x, c.y, c.z);
            }
        }
    }
    *last = now;
}

// ---------------------------------------------------------------------- Motion

fn posed(pose: Pose) -> Transform {
    Transform::from_translation(at(pose.at.x, pose.at.y, pose.at.s))
        .with_rotation(Quat::from_rotation_y(-pose.yaw) * Quat::from_rotation_z(-pose.roll))
}

fn moved(toy: &Toy, t: f32) -> Transform {
    let t = t + toy.phase;
    let mut it = toy.home;
    match toy.act {
        Act::Bounce => {
            let k = (t * 0.75).fract();
            it.translation.y += 4.0 * 3.4 * k * (1.0 - k);
            let flat = (1.0 - (k.min(1.0 - k) / 0.07)).clamp(0.0, 1.0);
            it.scale = v(1.0 + 0.16 * flat, 1.0 - 0.28 * flat, 1.0 + 0.16 * flat);
        }
        Act::Rock => {
            it.rotate_local_z((t * 2.1).sin() * 0.10);
            it.translation.y += (t * 4.2).sin().abs() * 0.08;
        }
        Act::Spin(speed) => it.rotate_local_z(t * speed),
        Act::Bob => {
            it.translation += v((t * 0.31).sin() * 0.8, (t * 1.9).sin() * 0.07, (t * 0.23).cos() * 0.6);
            it.rotate_y((t * 0.4).sin() * 0.7);
            it.rotate_local_z((t * 1.9).cos() * 0.07);
        }
        Act::Peek(down) => {
            let k = (t * 1.1).sin().clamp(-0.45, 0.45) / 0.45;
            it.translation.y -= down * (0.5 - 0.5 * k);
            it.rotate_local_y((t * 2.7).sin() * 0.35);
        }
        Act::Lurk(far) | Act::Snap(far) => {
            // It goes backwards on the way back. Nobody has dared to laugh.
            it.translation.z -= far * (0.5 - 0.5 * (t * 0.35).cos());
            it.translation.y += (t * 1.3).sin() * 0.05;
            if let Act::Snap(_) = toy.act {
                let k = (t * 0.45).fract();
                it.translation.y += 0.05;
                it.rotate_local_x(if k < 0.5 { k * 1.1 } else { (0.55 - (k - 0.5) * 11.0).max(0.0) });
            }
        }
        Act::Drip(deep) => {
            let k = (t * 0.42).fract();
            let falls = ((k - 0.45) / 0.42).max(0.0);
            it.scale = Vec3::splat((k / 0.45).min(1.0) * if falls < 1.0 { 1.0 } else { 0.0 });
            it.translation.y -= deep * (falls * falls).min(1.0);
        }
        Act::Flame(high) => {
            let wild = (t * 11.0).sin() * 0.12 + (t * 17.3).sin() * 0.09 + (t * 2.3).sin() * 0.12;
            it.scale = v(1.0 - wild * 0.5, high * (1.0 + wild), 1.0 - wild * 0.5);
            it.rotate_local_y(t * 2.0);
        }
        Act::Float => {
            it.translation += v((t * 0.07).sin() * 9.0, (t * 0.21).sin() * 1.6, (t * 0.05).cos() * 12.0);
            it.rotate_y(t * 0.06);
        }
        Act::Jet => {
            let high = 1.6 + 3.2 * (t * 1.4).sin().max(-0.4) + 1.3;
            it.scale = v(1.0, high.max(0.4), 1.0);
        }
    }
    it
}

fn nearby(game: Res<Game>, eye: Single<&Transform, With<Eye>>, mut all: Query<(&Within, &Transform, &mut Visibility), Without<Eye>>) {
    if game.world.road != Road::PuttPalace {
        return;
    }
    for (near, at, mut v) in &mut all {
        let here = (at.translation.z - eye.translation.z).abs() < near.0;
        v.set_if_neq(if here { Visibility::Inherited } else { Visibility::Hidden });
    }
}

fn animate(
    time: Res<Time>,
    game: Res<Game>,
    session: Res<Session>,
    mut works: Query<(&Works, &mut Transform), (Without<Toy>, Without<Flag>)>,
    mut toys: Query<(&Toy, &InheritedVisibility, &mut Transform), Without<Flag>>,
    mut flags: Query<(&mut Flag, &InheritedVisibility, &mut Transform, &Children), Without<Works>>,
    mut blades: Query<&mut Transform, (With<Propeller>, Without<Flag>, Without<Works>, Without<Toy>)>,
    mut cloth: Query<(&Cloth, &InheritedVisibility, &mut Transform), (Without<Propeller>, Without<Flag>, Without<Works>, Without<Toy>, Without<Beam>)>,
    mut beams: Query<(&Beam, &mut Transform, &mut Visibility), (Without<Propeller>, Without<Flag>, Without<Works>, Without<Toy>)>,
) {
    let w = &game.world;
    if w.road != Road::PuttPalace {
        return;
    }
    let holes = putt::holes();
    let round = w.putt.as_ref();
    for (it, mut t) in &mut works {
        let ticks = round.filter(|r| r.hole == it.hole).map_or(w.tick, |r| r.ticks(w.tick));
        if let Some(mover) = holes[it.hole].movers.get(it.mover) {
            *t = posed(mover.pose(ticks));
        }
    }
    if game.paused {
        return;
    }
    let (now, dt) = (time.elapsed_secs(), time.delta_secs().min(0.05));
    // What nobody sees stays as it is.
    for (toy, _, mut t) in toys.iter_mut().filter(|it| it.1.get()) {
        *t = moved(toy, now);
    }
    for (it, _, mut t) in cloth.iter_mut().filter(|it| it.1.get()) {
        let k = it.0 as f32;
        t.rotation = Quat::from_rotation_y((now * 5.2 - k * 1.05).sin() * (0.10 + 0.07 * k)) * Quat::from_rotation_z(-0.02 * k);
    }
    // They come on with the stars.
    let dark = round.is_some_and(|r| r.hole + 2 >= HOLES);
    for (it, mut t, mut v) in &mut beams {
        let a = now * 0.23 + it.0 as f32 * 1.9;
        t.rotation = Quat::from_rotation_z(a.sin() * 0.5) * Quat::from_rotation_x((a * 1.3).cos() * 0.35);
        v.set_if_neq(if dark { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (mut flag, _, mut t, children) in flags.iter_mut().filter(|it| it.1.get()) {
        let hole = &holes[flag.0];
        let cup = at(hole.cup.0, hole.floor(hole.cup.0, hole.cup.1), hole.cup.1);
        // Out of the way of whoever comes near, and in time for whoever is fast.
        let comes = |x: f32, s: f32, speed: f32| (x - hole.cup.0).hypot(s - hole.cup.1) < 9.0 + speed.abs() * 0.5;
        let rolls = |b: &sim::Ball| comes(b.pos.x, b.pos.s, b.vel.x.hypot(b.vel.s));
        let here = round.is_some_and(|r| r.hole == flag.0);
        let near = rolls(&w.ball)
            || comes(w.car.x, w.car.s, w.car.speed)
            || w.foot.is_some_and(|f| comes(f.x, f.s, 0.0))
            || here && (w.guests.iter().any(|g| rolls(&g.ball)) || session.remotes.iter().any(|r| comes(r.car.x, r.car.s, r.car_speed)));
        flag.1 += (f32::from(near) - flag.1) * (dt * 6.0).min(1.0);
        t.translation = cup + Vec3::Y * (flag.1 * (5.4 + (now * 2.6).sin() * 0.2) - 1.5 * (1.0 - flag.1));
        t.rotation = Quat::from_rotation_y((now * 0.7 + flag.0 as f32).sin() * 0.25);
        for child in children {
            if let Ok(mut blade) = blades.get_mut(*child) {
                blade.rotate_y(dt * (2.0 + 26.0 * flag.1));
            }
        }
    }
}

/// The eyes on the tunnel follow the ball, as far as eyes go.
fn gaze(time: Res<Time>, game: Res<Game>, mut eyes: Query<(&Gaze, &mut Transform)>) {
    let w = &game.world;
    let Some(round) = w.putt.as_ref().filter(|_| w.road == Road::PuttPalace) else { return };
    let ball = at(w.ball.pos.x, w.ball.pos.y, w.ball.pos.s);
    for (eye, mut t) in &mut eyes {
        let to = if round.hole == eye.1 { ball - eye.0 } else { Vec3::Z };
        let level = to.x.hypot(to.z).max(0.1);
        let want = Quat::from_rotation_y((to.x / level).asin().clamp(-0.75, 0.75)) * Quat::from_rotation_x((-to.y / level).atan().clamp(-0.5, 0.5));
        t.rotation = t.rotation.slerp(want, (time.delta_secs() * 7.0).min(1.0));
    }
}

/// Whether the way from one place to another goes through a mover, or close by.
fn hides(mover: &Mover, pose: Pose, from: Vec3, to: Vec3) -> bool {
    let back = posed(pose).compute_affine().inverse();
    let (a, b) = (back.transform_point3(from), back.transform_point3(to));
    let half = v(mover.half.x, mover.half.y, mover.half.s) + 0.5;
    let (mut enter, mut leave) = (0.0f32, 1.0f32);
    for k in 0..3 {
        let d = b[k] - a[k];
        if d.abs() < 1e-5 {
            if a[k].abs() > half[k] {
                return false;
            }
            continue;
        }
        let (p, q) = ((-half[k] - a[k]) / d, (half[k] - a[k]) / d);
        (enter, leave) = (enter.max(p.min(q)), leave.min(p.max(q)));
    }
    enter < leave
}

/// Whatever moves is only dots while it is between the camera and the car or the ball.
fn see_through(
    mut commands: Commands,
    game: Res<Game>,
    veil: Res<Veil>,
    look: Res<crate::scene::Look>,
    eye: Single<&Transform, With<Eye>>,
    mut works: Query<(Entity, &mut Works)>,
) {
    let w = &game.world;
    let Some(round) = w.putt.as_ref().filter(|_| w.road == Road::PuttPalace) else { return };
    let eye = eye.translation;
    let me = w.foot.map_or(at(w.car.x, floor(w.car.x, w.car.s) + 0.9, w.car.s), |f| at(f.x, f.y + 1.2, f.s));
    let ball = at(w.ball.pos.x, w.ball.pos.y, w.ball.pos.s);
    for (e, mut it) in &mut works {
        let mover = putt::holes()[it.hole].movers.get(it.mover).filter(|_| it.hole == round.hole);
        // The box is wider for one that is already thin, or it would flicker.
        let thin = mover.is_some_and(|m| {
            let pose = m.pose(round.ticks(w.tick));
            // From far above everything is in front of something.
            eye.distance(me) < 30.0 && [me, ball].iter().any(|&to| hides(m, pose, eye, to))
        });
        if thin != it.thin {
            it.thin = thin;
            let mut e = commands.entity(e);
            if thin {
                e.remove::<MeshMaterial3d<Ink>>().insert(MeshMaterial3d(veil.0.clone()));
            } else {
                e.remove::<MeshMaterial3d<Ghost>>().insert(MeshMaterial3d(look.ink.clone()));
            }
        }
    }
}

/// People beside a cup clap, and go wild when a ball is in.
fn cheer(time: Res<Time>, game: Res<Game>, mood: Res<crowd::Mood>, mut spots: Query<(&Fan, &mut Transform), Without<Person>>, mut people: Query<(&Fan, &mut Person)>) {
    let w = &game.world;
    let Some(round) = w.putt.as_ref().filter(|_| w.road == Road::PuttPalace) else { return };
    let hole = round.map();
    for (&Fan(k), mut spot) in &mut spots {
        let place = by_cup(hole, 2.0 + (k % 2) as f32 * 0.5, -2.4 + k as f32 * 2.2, false);
        let mut home = towards(place, at(hole.cup.0, 0.0, hole.cup.1));
        // People look along -z.
        home.rotate_local_y(PI);
        spot.set_if_neq(home);
    }
    if game.paused {
        return;
    }
    for (fan, mut person) in &mut people {
        let t = time.elapsed_secs() + fan.0 as f32 * 1.37;
        let feels = mood.lasts().then_some(mood.kind);
        let want = if feels == Some(crowd::Kind::Ooh) {
            // Hands to the head.
            let mut pose = rig::idle(t);
            pose.turn(rig::Joint::Head, Quat::from_rotation_x(0.12));
            let brow = person.frame.thigh + person.frame.shin + person.frame.torso + 0.36 * person.frame.head;
            for side in [-1.0, 1.0] {
                pose.reach(&person.frame, side, v(side * 0.17, brow, -0.04));
            }
            pose
        } else if feels == Some(crowd::Kind::Clap) {
            rig::slow_clap(t * 2.4)
        } else if round.sunk {
            [rig::fist_pump, rig::sprinkler, rig::chicken][fan.0 as usize % 3](t)
        } else {
            // One after the other they wave, or have had enough of standing still.
            match ((t / 5.0) as u32 + fan.0) % 4 {
                0 => rig::wave(t),
                1 => rig::slow_clap(t),
                _ => rig::idle(t),
            }
        };
        let share = (time.delta_secs() * 8.0).min(1.0);
        person.pose = person.pose.blend(&want, share);
    }
}

// --------------------------------------------------------------------- Confetti

const PAPER: [Rgb; 5] = [LEMON, AQUA, TANGERINE, WHITE, LILAC];

fn confetti(air: &mut Puffs, from: Vec3, n: usize, up: f32, wide: f32) {
    for k in 0..n {
        let (way, turn, more) = (air.any_way(), air.chance() * PI, air.chance());
        air.throw(Puff {
            kind: puffs::Kind::Glint,
            at: from + way * 0.6,
            speed: v(way.x * wide, up * (0.75 + 0.3 * more), way.z * wide),
            rise: -9.0,
            drag: 0.75,
            span: 1.7 + 0.5 * more,
            size: (0.30, 0.16),
            color: PAPER[k % PAPER.len()],
            solid: 1.0,
            turn,
            ..default()
        });
    }
}

/// A car goes up in a puff and a shower of paper, as its driver has done what there was to do.
fn farewell(air: &mut Puffs, place: Vec3, paper: bool) {
    for _ in 0..16 {
        let (way, turn) = (air.any_way(), air.chance() * PI);
        air.throw(Puff {
            at: place + way * v(0.9, 0.5, 1.4) + Vec3::Y * 0.8,
            speed: way * v(5.0, 2.0, 5.0) + Vec3::Y * 2.0,
            rise: 0.6,
            drag: 0.9,
            span: 0.9,
            size: (0.5, 1.7),
            color: 0xFFF3DC,
            turn,
            ..default()
        });
    }
    if paper {
        confetti(air, place + Vec3::Y, 46, 11.0, 5.0);
    }
}

#[derive(Default)]
struct Before {
    /// Where everybody's car was, by player. The first is ours.
    cars: HashMap<usize, Vec3>,
    time: f32,
    /// Seconds until the volcano and the fireworks have their turn.
    lava: f32,
    rocket: f32,
    /// For how long there are many more of them, as the last ball is in.
    volley: f32,
    /// Whether the ball is under a roof.
    under: bool,
    /// Who is down a cup or in a pit already: cars by player, and balls after those.
    down: HashSet<usize>,
}

/// Something comes down in a pit.
fn splash(air: &mut Puffs, place: Vec3, big: f32) {
    quirks::burst(air, place, (34.0 * big) as usize, 8.0 + 4.0 * big, 2.0 + 3.5 * big, quirks::FOAM);
    for k in 0..12 {
        let (sin, cos) = (k as f32 / 12.0 * TAU).sin_cos();
        let (way, turn) = (v(cos, 0.0, sin), air.chance() * PI);
        air.throw(Puff { at: place + way * big, speed: way * 4.0 * big + Vec3::Y * 2.0, rise: -2.0, drag: 0.9, span: 0.8, size: (0.4 * big, 1.3 * big), color: 0xDDF6F6, turn, ..default() });
    }
}

/// A car lands in the cup: dust from all round the rim.
fn thud(air: &mut Puffs, cup: Vec3) {
    for k in 0..22 {
        let (sin, cos) = (k as f32 / 22.0 * TAU).sin_cos();
        let (way, turn, more) = (v(cos, 0.0, sin), air.chance() * PI, air.chance());
        air.throw(Puff {
            at: cup + way * (CUP_RADIUS - 0.1),
            speed: way * (3.6 + more) + Vec3::Y * (2.2 + more),
            rise: 0.4,
            drag: 0.93,
            span: 0.8 + 0.2 * more,
            size: (0.35, 1.3),
            color: 0xF3E6C8,
            turn,
            ..default()
        });
    }
}

fn party(
    time: Res<Time>,
    game: Res<Game>,
    (session, settings): (Res<Session>, Res<Settings>),
    mut air: ResMut<Puffs>,
    mut heard: MessageWriter<Wonder>,
    mut events: MessageReader<GameEvent>,
    (mut before, mut aside): (Local<Before>, Local<Aside<Before>>),
) {
    aside.turn(game.film.clip(), &mut before);
    let w = &game.world;
    let Some(round) = w.putt.as_ref().filter(|_| w.road == Road::PuttPalace && w.mode == Mode::Golf) else {
        events.clear();
        before.cars.clear();
        return;
    };
    let hole = round.map();
    for GameEvent(event) in events.read() {
        if let Event::Sunk(i, _) = event
            && let Some(hole) = putt::holes().get(*i as usize)
        {
            let (x, s) = hole.cup;
            let paper = settings.effects.throws_paper();
            if paper {
                confetti(&mut air, at(x, hole.floor(x, s) + 0.5, s), 90, 17.0, 6.0);
            }
            if *i as usize + 1 == HOLES {
                before.volley = 9.0;
                for side in [-9.0, 9.0].into_iter().filter(|_| paper) {
                    confetti(&mut air, at(x + side, hole.floor(x, s) + 0.5, s), 70, 22.0, 5.0);
                }
            }
        }
    }
    let fresh = w.time < before.time;
    before.time = w.time;
    if fresh {
        before.cars.clear();
    }
    let gone = |ride: u32| w.vehicle(ride as usize).is_none();
    let mine = (0, w.foot.is_some() && gone(w.ride), w.car.x, w.car.s);
    let others = session.remotes.iter().enumerate().map(|(i, r)| (i + 1, r.foot.is_some() && gone(r.ride), r.car.x, r.car.s));
    for (who, on_foot, x, s) in std::iter::once(mine).chain(others) {
        if !on_foot {
            before.cars.insert(who, at(x, floor(x, s), s));
        } else if let Some(place) = before.cars.remove(&who) {
            farewell(&mut air, place, settings.effects.throws_paper());
        }
    }
    let cup = at(hole.cup.0, hole.floor(hole.cup.0, hole.cup.1), hole.cup.1);
    let pit = |x: f32, s: f32| hole.pits.iter().any(|p| p.has(x, s));
    let mine = (w.foot.is_none() && w.crashed > 0.0, w.car.x, w.car.s, w.ball.pos);
    let others = session.remotes.iter().map(|r| (r.foot.is_none() && r.crashed, r.car.x, r.car.s, r.ball));
    for (who, (stuck, x, s, ball)) in std::iter::once(mine).chain(others).enumerate() {
        let sits = (x - cup.x).hypot(s + cup.z) < CUP_RADIUS;
        if !(stuck && (sits || pit(x, s))) {
            before.down.remove(&(who * 2));
        } else if before.down.insert(who * 2) {
            if sits { thud(&mut air, cup) } else { splash(&mut air, at(x, WATER, s), 1.6) }
        }
        if !(ball.y < WATER + sim::BALL_RADIUS && pit(ball.x, ball.s)) {
            before.down.remove(&(who * 2 + 1));
        } else if before.down.insert(who * 2 + 1) {
            splash(&mut air, at(ball.x, WATER, ball.s), 0.8);
        }
    }
    if game.paused {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    // Whoever swallowed the ball lets it out again with a burp.
    let b = w.ball.pos;
    let under = hole.roofs.iter().find(|r| r.area.has(b.x, b.s));
    if before.under && under.is_none() && let Some(roof) = hole.roofs.iter().find(|r| b.s > r.area.s.1) {
        quirks::burst(&mut air, at(b.x, 1.2, roof.area.s.1 + 1.0), 40, 8.0, 6.0, &[0xB7E07A, 0x8FCB5A, 0xE4F5B0]);
    }
    before.under = under.is_some();
    let holes = putt::holes();
    before.lava -= dt;
    let volcano = holes.iter().position(|h| theme(h) == Theme::Volcano).filter(|i| round.hole.abs_diff(*i) <= 1);
    if let Some(volcano) = volcano
        && before.lava < 0.0
    {
        before.lava = 3.4;
        let crater = peak(&holes[volcano]).translation + Vec3::Y * 16.0 * PEAK;
        heard.write(Marvel::Eruption.at(crater));
        for k in 0..26 {
            let (way, turn) = (air.any_way(), air.chance() * PI);
            let smoke = k % 4 == 0;
            air.throw(Puff {
                kind: if smoke { puffs::Kind::Smoke } else { puffs::Kind::Glint },
                at: crater + way * 1.2,
                speed: v(way.x * 7.0, 17.0 + way.y * 5.0, way.z * 7.0),
                rise: if smoke { 1.0 } else { -12.0 },
                drag: if smoke { 0.8 } else { 0.1 },
                span: 2.0,
                size: if smoke { (1.6, 6.0) } else { (0.9, 0.35) },
                color: if smoke { 0x8A7790 } else { any(&[0xFFB22E, 0xF58B3C, 0xFFDD66], rand(k, 95)) },
                turn,
                ..default()
            });
        }
    }
    before.rocket -= dt;
    before.volley -= dt;
    if before.rocket < 0.0 && round.hole + 1 >= HOLES {
        let wild = before.volley > 0.0;
        before.rocket = if wild { 0.22 } else { 0.9 + air.chance() * 0.3 };
        // Beside the palace, or right over the last cup.
        let side = if air.chance() < 0.0 { -1.0 } else { 1.0 };
        let middle = if wild {
            at(hole.cup.0 + air.chance() * 30.0, 30.0 + air.chance() * 10.0, hole.to + 24.0)
        } else {
            throne().translation + v(side * (62.0 + air.chance() * 22.0), 74.0 + air.chance() * 22.0, 8.0)
        };
        heard.write(Marvel::Rocket.at(middle));
        let size = if wild { 1.2 } else { 3.4 };
        let color = any(&PAPER, air.chance() * 0.5 + 0.5);
        for _ in 0..60 {
            let way = air.any_way().normalize_or(Vec3::Y);
            let turn = air.chance() * PI;
            air.throw(Puff { kind: puffs::Kind::Glint, at: middle, speed: way * if wild { 22.0 } else { 38.0 }, rise: -5.0, drag: 0.85, span: 1.9, size: (size, size * 0.3), color, solid: 1.0, turn, ..default() });
        }
    }
}
