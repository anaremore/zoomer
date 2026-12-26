//! What stands on the road for a chase: the closed ends, the van with a place to pull up at, spikes,
//! bags that fell out, and an arrow over whoever is wanted.

use bevy::{camera::visibility::NoFrustumCulling, light::NotShadowCaster, prelude::*};
use sim::{HALF_ROAD, Kind, Road, chase::{ENDS, VAN_X}};

use super::Round;
use crate::{
    film::Aside,
    Game,
    art::{Rgb, Shape},
    clips::Cast,
    epic::puffs::{self, Puff, Puffs},
    hud::PINK,
    net::Session,
    rides,
    scene::{Draw, Look, arrow_mesh},
    shade,
    track::{at, facing},
};

/// Hidden during a chase, where nobody finishes.
#[derive(Component)]
pub struct FinishGate;

#[derive(Component)]
struct Prop;
/// Up in the air: over the robber, or over the van.
#[derive(Component)]
enum Arrow {
    Robber,
    Van,
}
/// Lies there for so many seconds.
#[derive(Component)]
struct Loot(f32);

const RUBBER: Rgb = 0x2A2536;
const RUBBER_LIGHT: Rgb = 0x3B3550;
const WHITE: Rgb = 0xFFF6E4;
const RED: Rgb = 0xE8374A;
const STEEL: Rgb = 0xB9BDD0;
const SACK: Rgb = 0xE0B765;
const GREEN: Rgb = 0x7BE0A0;
/// The van waits behind the barrier, where nobody can run into it.
const PARKED: f32 = HALF_ROAD + 2.3;
/// Half of the length of the place in front of it.
const ROOM: f32 = 13.0;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (gates, build, arrows, loot.before(puffs::Drawn)).after(Draw).in_set(Cast));
}

/// Old tires across the whole road, and boards that say so. Seen from -z.
pub fn barrier() -> Shape {
    let mut m = Shape::new();
    let count = 22;
    for i in 0..count {
        let x = (i as f32 + 0.5) / count as f32 * 2.0 * HALF_ROAD - HALF_ROAD;
        for k in 0..3 {
            let color = if k == 1 && i % 2 == 0 { WHITE } else if (i + k) % 2 == 0 { RUBBER } else { RUBBER_LIGHT };
            m.column(Vec3::new(x, 0.37 * k as f32, 0.62), 0.33, (0.57, 0.53), 9, color);
        }
    }
    // A long board with stripes, above the tires.
    for side in [-1.0, 0.0, 1.0] {
        let middle = side * 8.4;
        for post in [-3.4, 3.4] {
            m.cube(Vec3::new(middle + post, 0.95, 1.45), Vec3::new(0.14, 1.9, 0.14), STEEL);
        }
        for i in 0..12 {
            let x = middle - 3.85 + (i as f32 + 0.5) * 0.642;
            m.cube(Vec3::new(x, 1.62, 1.32), Vec3::new(0.642, 0.46, 0.08), if i % 2 == 0 { RED } else { WHITE });
        }
        for post in [-3.4, 3.4] {
            m.glowing().cube(Vec3::new(middle + post, 2.0, 1.45), Vec3::new(0.24, 0.2, 0.24), 0xFFB347).lit();
        }
    }
    m
}

/// A row of spikes across one half of the road, around 0.
pub fn spikes() -> Shape {
    let mut m = Shape::new();
    let wide = HALF_ROAD + 0.6;
    m.cube(Vec3::new(0.0, 0.05, 0.0), Vec3::new(wide, 0.1, 0.9), 0x2C2440);
    for i in 0..26 {
        let x = (i as f32 + 0.5) / 26.0 * wide - wide / 2.0;
        for z in [-0.27, 0.0, 0.27] {
            m.column(Vec3::new(x, 0.1, z), 0.26, (0.075, 0.0), 4, STEEL);
        }
    }
    // To be seen from far enough away to get out of the way.
    for end in [-1.0, 1.0] {
        m.glowing().cube(Vec3::new(end * (wide / 2.0 - 0.15), 0.42, 0.0), Vec3::new(0.26, 0.5, 0.26), RED).lit();
    }
    for i in 0..9 {
        let x = (i as f32 + 0.5) / 9.0 * wide - wide / 2.0;
        m.glowing().cube(Vec3::new(x, 0.13, 0.41), Vec3::new(0.5, 0.06, 0.1), if i % 2 == 0 { RED } else { WHITE }).lit();
    }
    m
}

/// The van on a place of its own beside the road, and the frame on the road to pull up in.
/// The middle of the road is at 0.
pub fn lay_by() -> Shape {
    let mut m = Shape::new();
    m.cube(Vec3::new(PARKED + 0.35, -0.78, 0.0), Vec3::new(4.5, 1.6, 9.0), 0x8E879F);
    for it in [rides::shape(Kind::Van, 1), shade::shape(Kind::Van)] {
        m.add(&it, Transform::from_xyz(PARKED, 0.02, 0.0));
    }
    m.glowing();
    let (inner, outer) = (VAN_X - 5.5, HALF_ROAD - 0.3);
    for x in [inner, outer] {
        m.cube(Vec3::new(x, 0.03, 0.0), Vec3::new(0.18, 0.08, 2.0 * ROOM), GREEN);
    }
    for z in [-ROOM, ROOM] {
        m.cube(Vec3::new((inner + outer) / 2.0, 0.03, z), Vec3::new(outer - inner - 0.2, 0.08, 0.18), GREEN);
    }
    m
}

fn bag() -> Shape {
    let mut m = Shape::new();
    m.sphere(Vec3::new(0.0, 0.42, 0.0), Vec3::new(0.46, 0.44, 0.4), (6, 9), |_, _| SACK);
    m.column(Vec3::new(0.0, 0.76, 0.0), 0.26, (0.13, 0.24), 7, SACK);
    m.cube(Vec3::new(0.0, 0.8, 0.0), Vec3::new(0.32, 0.07, 0.32), RED);
    m
}

fn gates(game: Res<Game>, mut gates: Query<&mut Visibility, With<FinishGate>>) {
    let want = if game.world.chase.is_some() { Visibility::Hidden } else { Visibility::Inherited };
    gates.iter_mut().for_each(|mut v| _ = v.set_if_neq(want));
}

/// Meshes that are made once.
#[derive(Default)]
struct Kept {
    barrier: Option<Handle<Mesh>>,
    spikes: Handle<Mesh>,
    lay_by: Handle<Mesh>,
    beam: Handle<Mesh>,
    air: Handle<StandardMaterial>,
    arrows: [Handle<Mesh>; 2],
}

/// What is there now, to notice when that changes.
#[derive(Clone, Copy, PartialEq)]
struct There {
    road: Road,
    van: Option<f32>,
    spikes: Option<(f32, f32)>,
}

fn build(
    mut commands: Commands,
    (game, look): (Res<Game>, Res<Look>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut air: ResMut<Assets<StandardMaterial>>,
    mut kept: Local<Kept>,
    mut there: Local<Option<There>>,
    old: Query<Entity, With<Prop>>,
) {
    let w = &game.world;
    let want = w.chase.map(|c| There { road: w.road, van: c.van, spikes: c.spikes.filter(|s| !s.used).map(|s| (s.s, s.side)) });
    if *there == want {
        return;
    }
    *there = want;
    old.iter().for_each(|e| commands.entity(e).despawn());
    let Some(want) = want else { return };
    if kept.barrier.is_none() {
        let light = StandardMaterial {
            base_color: Color::srgba(0.35, 1.0, 0.6, 0.10),
            unlit: true,
            fog_enabled: false,
            alpha_mode: AlphaMode::Add,
            cull_mode: None,
            ..default()
        };
        *kept = Kept {
            barrier: Some(meshes.add(barrier().build())),
            spikes: meshes.add(spikes().build()),
            lay_by: meshes.add(lay_by().build()),
            beam: meshes.add(Cylinder { radius: 1.6, half_height: 45.0 }.mesh().resolution(18).without_caps().build()),
            air: air.add(light),
            arrows: [PINK, Color::srgb_u8(0x7B, 0xE0, 0xA0)].map(|color| {
                let c = color.to_srgba();
                let byte = |v: f32| (v * 255.0) as u32;
                meshes.add(arrow_mesh(byte(c.red) << 16 | byte(c.green) << 8 | byte(c.blue)))
            }),
        };
    }
    let road = want.road;
    let place = |x: f32, s: f32, turn: f32| Transform::from_translation(at(road, x, 0.0, s)).with_rotation(facing(road, s, turn));
    let mut put = |mesh: &Handle<Mesh>, place: Transform| {
        commands.spawn((Prop, Mesh3d(mesh.clone()), MeshMaterial3d(look.ink.clone()), place)).id()
    };
    if let Some(barrier) = &kept.barrier {
        put(barrier, place(0.0, ENDS.0, 0.0));
        put(barrier, place(0.0, ENDS.1, std::f32::consts::PI));
    }
    if let Some((s, side)) = want.spikes {
        put(&kept.spikes, place(side * (HALF_ROAD - 0.6) / 2.0, s, 0.0));
    }
    if let Some(s) = want.van {
        put(&kept.lay_by, place(0.0, s, 0.0));
        let mut beam = place(VAN_X - 2.0, s, 0.0);
        beam.translation.y += 45.0;
        commands.spawn((Prop, Mesh3d(kept.beam.clone()), MeshMaterial3d(kept.air.clone()), beam, NotShadowCaster, NoFrustumCulling));
    }
    for (which, mesh) in [Arrow::Robber, Arrow::Van].into_iter().zip(&kept.arrows) {
        commands.spawn((Prop, which, Mesh3d(mesh.clone()), MeshMaterial3d(look.ink.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster));
    }
}

fn arrows(
    (game, session, time): (Res<Game>, Res<Session>, Res<Time>),
    mut arrows: Query<(&Arrow, &mut Transform, &mut Visibility)>,
) {
    let round = Round::of(&game, &session).filter(|r| r.chase.ending.is_none() && game.intro().is_none());
    let t = time.elapsed_secs();
    for (arrow, mut place, mut visible) in &mut arrows {
        let spot = round.as_ref().and_then(|r| match arrow {
            // The robber knows where they are.
            Arrow::Robber if r.robber || r.unknown().is_some() => None,
            Arrow::Robber => {
                let ((x, s), now) = r.target();
                let tall = r.session.remotes.iter().find(|o| o.id == r.chase.robber && now).map_or(1.6, |o| o.kind.spec().height);
                Some((x, s, tall + 1.8, r.here().1))
            }
            Arrow::Van => r.chase.van.map(|s| (VAN_X - 2.0, s, 4.4, r.here().1)),
        });
        visible.set_if_neq(if spot.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((x, s, high, from)) = spot else { continue };
        // Larger far away, or nobody would find it.
        let size = 1.0 + ((s - from).abs() / 90.0).min(4.0);
        place.translation = at(game.world.road, x, high + (t * 4.0).sin() * 0.25 * size, s);
        place.rotation = Quat::from_rotation_y(t * 2.0);
        place.scale = Vec3::splat(size);
    }
}

/// A bag falls out of the trunk, with some of what was in it.
fn loot(
    mut commands: Commands,
    (game, session, look, time): (Res<Game>, Res<Session>, Res<Look>, Res<Time>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut puffs: ResMut<Puffs>,
    (mut before, mut aside): (Local<(u8, u32)>, Local<Aside<(u8, u32)>>),
    mut mesh: Local<Option<Handle<Mesh>>>,
    mut lying: Query<(Entity, &mut Loot)>,
) {
    let turned = aside.turn(game.film.clip(), &mut before);
    let w = &game.world;
    let round = Round::of(&game, &session);
    let now = round.map_or((0, 0), |r| (r.chase.bags, w.tick));
    let was = std::mem::replace(&mut *before, now);
    let anew = turned || round.is_none() || now.1 < was.1;
    for (entity, mut bag) in &mut lying {
        bag.0 -= time.delta_secs();
        if bag.0 < 0.0 || anew {
            commands.entity(entity).despawn();
        }
    }
    let Some(round) = round.filter(|_| !anew && now.0 < was.0 && was.1 > 0) else { return };
    let (x, s) = if round.robber { round.here() } else { round.target().0 };
    let middle = at(w.road, x, 0.9, s);
    let mesh = mesh.get_or_insert_with(|| meshes.add(bag().build()));
    commands.spawn((Loot(9.0), Mesh3d(mesh.clone()), MeshMaterial3d(look.ink.clone()), Transform::from_translation(at(w.road, x, 0.0, s))));
    for i in 0..34 {
        let way = puffs.any_way();
        let turn = puffs.chance() * 3.0;
        puffs.throw(Puff {
            kind: puffs::Kind::Smoke,
            at: middle,
            speed: Vec3::new(way.x * 7.0, 4.5 + way.y * 3.0, way.z * 7.0),
            rise: -5.0,
            drag: 1.4,
            span: 1.5 + way.x.abs(),
            size: (0.16, 0.13),
            color: if i % 3 == 0 { WHITE } else { GREEN },
            solid: 0.95,
            turn,
            shop: false,
        });
    }
}

const _: () = assert!(PARKED > HALF_ROAD + 1.0);
