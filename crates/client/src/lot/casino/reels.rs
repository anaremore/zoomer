//! The machines of the casino, for whoever sits at one: the reels, what they bring, and the lights when they do. Where
//! they stop is up to the server, see `protocol::slots`. Money and buttons are in `table`.

use std::collections::HashMap;

use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster};
use protocol::slots::{Play, REEL, STAKE, Symbol, THREE, pays};
use sim::casino::{SEAT, machine};

use super::*;
use crate::{finale::thousands, net::{Session, Status}, scene::{Draw, Look}, signs::disk};

const INK: Rgb = 0x23202E;
const RED: Rgb = 0xD2452E;
/// When each reel stands still, in seconds after the pull, and when everybody has seen what it is.
const STOPS: [f32; 3] = [1.1, 1.5, 1.95];
pub const SEEN: f32 = 2.05;
/// How far two symbols are apart on a reel, as an angle, and how big the reels are.
const APART: f32 = 0.68;
const ROUND: f32 = 0.205;
/// How far the glass leans back.
pub const LEANS: f32 = 0.197;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, spin.after(Draw));
}

/// Everybody who sits at a machine, for whoever is in the casino.
pub fn plays<'a>(game: &Game, session: &'a Session) -> &'a [Play] {
    let here = game.world.road == Road::Casino && session.status == Status::Playing;
    session.room.as_ref().filter(|_| here).map_or(&[], |r| &r.slots)
}

/// The middle of its front on the floor, turned towards whoever plays.
pub fn place(i: usize) -> Transform {
    let (x, s, side) = machine(i);
    stand(x, 0.0, s, side * FRAC_PI_2)
}

pub fn stool(i: usize) -> (f32, f32) {
    let (x, s, side) = machine(i);
    (x + side * SEAT, s)
}

/// About 0.15 wide and high, for whoever looks along -z at it.
pub fn symbol(m: &mut Shape, what: Symbol, at: Vec3, size: f32) {
    let p = |x: f32, y: f32| at + v(x, y, 0.0) * size;
    let front = |x: f32, y: f32| p(x, y) + Vec3::Z * 0.0015;
    let bar = |m: &mut Shape, (x, y): (f32, f32), (w, h): (f32, f32), color: Rgb| {
        m.quad(p(x - w, y - h), p(x + w, y - h), p(x + w, y + h), p(x - w, y + h), color);
    };
    match what {
        Symbol::Albatross => {
            disk(m, p(0.0, 0.0), 0.074 * size, INK);
            disk(m, front(0.0, 0.0), 0.067 * size, GOLD);
            let q = |x: f32, y: f32| front(x, y) + Vec3::Z * 0.0015;
            for side in [-1.0f32, 1.0] {
                let (a, b, c, d) = (q(0.0, 0.010), q(side * 0.030, 0.032), q(side * 0.060, 0.012), q(side * 0.026, 0.008));
                if side > 0.0 { m.quad(a, d, c, b, 0xFFFDF2) } else { m.quad(a, b, c, d, 0xFFFDF2) };
            }
            m.tri(q(-0.012, 0.012), q(0.0, -0.040), q(0.012, 0.012), 0xFFFDF2);
            m.tri(q(-0.007, 0.012), q(0.007, 0.012), q(0.0, 0.034), RED);
        }
        Symbol::Seven => _ = write(m, Face::Slab, "7", p(0.0, 0.0), 0.150 * size, 0.14 * size, RED),
        Symbol::Cup => {
            m.quad(p(-0.030, -0.018), p(0.030, -0.018), p(0.050, 0.062), p(-0.050, 0.062), 0x2A93A0);
            m.quad(front(-0.052, 0.050), front(0.052, 0.050), front(0.054, 0.066), front(-0.054, 0.066), GOLD);
            bar(m, (0.0, -0.034), (0.008, 0.018), GOLD);
            bar(m, (0.0, -0.058), (0.034, 0.009), INK);
        }
        Symbol::Tire => {
            disk(m, p(0.0, 0.0), 0.066 * size, INK);
            disk(m, front(0.0, 0.0), 0.040 * size, 0xC9D2D6);
            disk(m, front(0.0, 0.0) + Vec3::Z * 0.0015, 0.014 * size, INK);
        }
        Symbol::Flag => {
            bar(m, (-0.026, 0.004), (0.005, 0.064), INK);
            m.tri(p(-0.021, 0.066), p(-0.021, 0.008), p(0.056, 0.037), RED);
            bar(m, (0.0, -0.062), (0.052, 0.008), 0x4E9A55);
        }
        Symbol::Tee => {
            m.quad(p(-0.007, -0.070), p(0.007, -0.070), p(0.012, 0.000), p(-0.012, 0.000), 0xE08A2E);
            bar(m, (0.0, 0.004), (0.028, 0.006), 0xE08A2E);
            disk(m, p(0.0, 0.040), 0.034 * size, INK);
            disk(m, front(0.0, 0.040), 0.028 * size, 0xFFFFFF);
        }
    }
}

/// Where a symbol so many places above the middle of the glass is, as if it were on a drum.
fn on_drum(reel: usize, above: f32) -> Option<Transform> {
    let angle = above * APART;
    (angle.abs() < 1.35).then(|| Transform::from_xyz((reel as f32 - 1.0) * 0.25, angle.sin() * ROUND, 0.012).with_scale(v(1.0, angle.cos(), 1.0)))
}

/// The three reels of a machine at which nobody sits, for the middle of its glass.
pub fn still(m: &mut Shape, stops: [usize; 3]) {
    for (reel, stop) in stops.into_iter().enumerate() {
        for by in -1..=1i32 {
            let Some(at) = on_drum(reel, by as f32) else { continue };
            let mut one = Shape::new();
            one.glowing();
            symbol(&mut one, REEL[(stop as i32 + by).rem_euclid(20) as usize], Vec3::ZERO, 1.0);
            m.add(&one, at);
        }
    }
}

/// How far a reel has come so many seconds after the pull, in symbols.
fn at(reel: usize, from: u8, to: u8, age: f32) -> f32 {
    let (from, to) = (f32::from(from), f32::from(to));
    let way = (to - from).rem_euclid(20.0) + 20.0 * (1.0 + reel as f32);
    let t = (age / STOPS[reel]).clamp(0.0, 1.0);
    // It runs, and is caught within the last few symbols.
    from + way * (1.0 - (1.0 - t).powf(1.7))
}

/// A machine that is played.
struct Spins {
    play: Play,
    from: [u8; 3],
    age: f32,
    root: Entity,
    symbols: Vec<Entity>,
    lights: [Entity; 2],
}

/// What each machine shows now, for the words over it: how much it has just brought, and to whom.
#[derive(Resource, Default)]
pub struct Won(pub Vec<(Play, u32)>);

fn spin(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (game, session, look): (Res<Game>, Res<Session>, Option<Res<Look>>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut won: ResMut<Won>,
    mut made: Local<Option<([Handle<Mesh>; 6], Handle<Mesh>, [Handle<Mesh>; 2])>>,
    mut there: Local<HashMap<u8, Spins>>,
    mut parts: Query<(&mut Transform, &mut Visibility, &mut Mesh3d)>,
) {
    let Some(look) = look else { return };
    let plays = plays(&game, &session);
    if plays.is_empty() && there.is_empty() {
        return;
    }
    let (symbols, front, bulbs) = made.get_or_insert_with(|| {
        let one = |(what, _): (Symbol, u32)| {
            let mut m = Shape::new();
            m.glowing();
            symbol(&mut m, what, Vec3::ZERO, 1.0);
            meshes.add(m.build())
        };
        let symbols = THREE.map(one);
        (symbols, meshes.add(panel().build()), [0, 1].map(|k| meshes.add(lights(k).build())))
    });
    there.retain(|player, spins| {
        let stays = plays.iter().any(|p| p.player == *player && p.machine == spins.play.machine);
        if !stays {
            commands.entity(spins.root).despawn();
        }
        stays
    });
    won.0.clear();
    let dt = time.delta_secs().min(0.05);
    for play in plays {
        let it = there.entry(play.player).or_insert_with(|| {
            let ink = MeshMaterial3d(look.ink.clone());
            let part = |mesh: &Handle<Mesh>, shown: Visibility| (Mesh3d(mesh.clone()), ink.clone(), Transform::default(), shown, NotShadowCaster, RenderLayers::layer(0));
            let root = commands.spawn((place(play.machine.into()), Visibility::default())).id();
            let glass = commands.spawn((in_front(), Visibility::default(), ChildOf(root))).id();
            commands.spawn((part(front, Visibility::Inherited), ChildOf(root)));
            let lights = [0, 1].map(|k| commands.spawn((part(&bulbs[k], Visibility::Hidden), ChildOf(glass))).id());
            let symbols = (0..15).map(|_| commands.spawn((part(&symbols[0], Visibility::Hidden), ChildOf(glass))).id()).collect();
            Spins { play: *play, from: play.stops, age: 60.0, root, symbols, lights }
        });
        if it.play.pull != play.pull {
            (it.from, it.play, it.age) = (it.play.stops, *play, 0.0);
        }
        it.age += dt;
        for (i, entity) in it.symbols.iter().enumerate() {
            let Ok((mut place, mut shown, mut mesh)) = parts.get_mut(*entity) else { continue };
            let reel = i / 5;
            let now = at(reel, it.from[reel], it.play.stops[reel], it.age);
            let nearest = now.round();
            let which = nearest as i32 + i as i32 % 5 - 2;
            let to = on_drum(reel, which as f32 - now);
            shown.set_if_neq(if to.is_some() { Visibility::Inherited } else { Visibility::Hidden });
            let Some(to) = to else { continue };
            place.set_if_neq(to);
            let what = REEL[which.rem_euclid(20) as usize];
            let kind = &symbols[THREE.iter().position(|t| t.0 == what).unwrap_or(0)];
            if mesh.0 != *kind {
                mesh.0 = kind.clone();
            }
        }
        let brings = pays(it.play.stops) * STAKE;
        let fresh = brings > 0 && (SEEN..SEEN + 4.0).contains(&it.age);
        if fresh {
            won.0.push((it.play, brings));
        }
        // Each goes on three times in two seconds, which nobody's eyes mind.
        let on = (it.age * 3.0) as usize % 2;
        for (k, light) in it.lights.iter().enumerate() {
            if let Ok((_, mut shown, _)) = parts.get_mut(*light) {
                shown.set_if_neq(if fresh && on == k { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
    }
}

/// The middle of the glass over the reels.
pub fn glass() -> Transform {
    Transform::from_xyz(0.0, 1.37, -0.05 - 0.47 / 0.85 * 0.17 + 0.040).with_rotation(Quat::from_rotation_x(-LEANS))
}

/// The same for a machine that is played, whose reels cover the painted ones.
fn in_front() -> Transform {
    glass() * Transform::from_xyz(0.0, 0.0, 0.035)
}

/// Clean reels over the painted ones, and what everything brings.
fn panel() -> Shape {
    let mut glass_plate = Shape::new();
    glass_plate.glowing();
    let sharp = Corner::Round(0.012);
    signs::sheet(&mut glass_plate, v(0.0, 0.0, 0.0), (0.77, 0.52), sharp, NIGHT);
    for reel in 0..3 {
        signs::sheet(&mut glass_plate, v((reel as f32 - 1.0) * 0.25, 0.0, 0.006), (0.225, 0.445), sharp, 0xFFF6E0);
    }
    // The line that counts.
    for side in [-1.0f32, 1.0] {
        let x = side * 0.383;
        let (a, b, c) = (v(x, 0.028, 0.008), v(x, -0.028, 0.008), v(x - side * 0.034, 0.0, 0.008));
        if side > 0.0 { glass_plate.tri(a, c, b, RED) } else { glass_plate.tri(b, c, a, RED) };
    }
    let mut m = Shape::new();
    m.add(&glass_plate, in_front());
    m.glowing();
    let top = v(0.0, 1.98, -0.168);
    signs::sheet(&mut m, top, (0.80, 0.42), Corner::Round(0.02), GOLD);
    signs::sheet(&mut m, top + Vec3::Z * 0.003, (0.77, 0.39), Corner::Round(0.015), 0x2B2140);
    for (i, (what, times)) in THREE.into_iter().enumerate() {
        let cell = top + v(-0.34 + (i % 2) as f32 * 0.36, 0.125 - (i / 2) as f32 * 0.125, 0.006);
        for k in 0..3 {
            symbol(&mut m, what, cell + v(k as f32 * 0.058, 0.0, 0.0), 0.36);
        }
        write(&mut m, Face::Slab, &thousands(times * STAKE), cell + v(0.240, 0.0, 0.0), 0.062, 0.125, LIGHT);
    }
    m
}

/// Every other bulb around the glass.
fn lights(which: usize) -> Shape {
    let mut m = Shape::new();
    m.glowing();
    let across = (0..10).flat_map(|i| [(-0.36 + i as f32 * 0.08, 0.248), (-0.36 + i as f32 * 0.08, -0.248)]);
    let down = (0..5).flat_map(|i| [(-0.376, 0.16 - i as f32 * 0.08), (0.376, 0.16 - i as f32 * 0.08)]);
    for (i, (x, y)) in across.chain(down).enumerate() {
        if (i / 2 + i) % 2 == which {
            disk(&mut m, v(x, y, 0.020), 0.017, GOLD);
        }
    }
    m
}

/// Over a machine, for everybody who doesn't play it.
pub fn over(play: &Play) -> Vec3 {
    place(play.machine.into()).transform_point(v(0.0, 2.45, -0.2))
}

/// Whether a reel stopped between these two times after the pull.
pub fn clicks(before: f32, now: f32) -> bool {
    STOPS.iter().any(|s| (before..now).contains(s))
}
