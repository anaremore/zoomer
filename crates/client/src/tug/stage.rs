//! What stands and rolls on the road: the ball, a goal at each end, the way there, and where the next ball comes down.

use bevy::{light::NotShadowCaster, prelude::*};
use sim::{HALF_ROAD, Phase, Road, tug::{END, GOAL, MIDDLE, NEXT, RADIUS, team, way}};

use super::{TEAMS, falls, middle};
use crate::{
    Game,
    art::{Rgb, Shape},
    audio::{Play, shots},
    clips::Cast,
    epic::puffs::{self, Puff, Puffs},
    getaway::barrier,
    lettering::Face,
    scene::{Draw, Look, MARK, arrow_mesh},
    signs::{self, Corner},
    track::{at, facing, lying},
};

const CREAM: Rgb = 0xFBEBCF;
const DIMPLE: Rgb = 0xDCD0BC;
const STRIPE: Rgb = 0xE8374A;
const DARK: Rgb = 0x241D3A;
/// How high the boards over the goals hang. The camera has to fit below.
const HIGH: f32 = 13.4;
/// The ring around the place where the ball comes down is so much wider when there is a long time left.
const CLOSES: f32 = 3.2;

/// What hangs over the road and would be in the way of the camera.
#[derive(Component)]
pub struct Overhead;
#[derive(Component)]
struct Giant;
/// A goal, an end of the road or a mark on it.
#[derive(Component)]
struct Prop;
/// Over a ball far away.
#[derive(Component)]
struct Arrow;
/// Where the next one comes down: its edge, a ring that closes around that, and its shadow.
#[derive(Component)]
enum Landing {
    Edge,
    Ring,
    Shadow,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, ((overhead, roll, build), (landing, arrow, throw.before(puffs::Drawn)).after(build)).after(Draw).in_set(Cast));
    app.add_systems(Update, hear.after(Draw));
}

fn overhead(game: Res<Game>, mut all: Query<&mut Visibility, With<Overhead>>) {
    let want = if game.world.tug.is_some() { Visibility::Hidden } else { Visibility::Inherited };
    all.iter_mut().for_each(|mut v| _ = v.set_if_neq(want));
}

/// Two flagsticks with a board between them, for those who come from the middle.
fn goal(color: Rgb, ours: bool) -> Shape {
    let mut m = Shape::new();
    let x = HALF_ROAD + 0.9;
    for side in [-1.0, 1.0] {
        for i in 0..7 {
            m.column(Vec3::new(side * x, i as f32 * 2.1, 0.0), 2.1, (0.26, 0.26), 10, if i % 2 == 0 { color } else { CREAM });
        }
        m.column(Vec3::new(side * x, -0.6, 0.0), 1.1, (0.8, 0.6), 10, DARK);
        // The flag blows away from the road.
        let flag = |dx: f32, y: f32| Vec3::new(side * (x + 0.2 + dx), 14.7 + y, 0.0);
        let (a, b, c) = (flag(0.0, 0.0), flag(3.4, -1.0), flag(0.0, -2.0));
        m.tri(a, b, c, color).tri(a, c, b, color);
    }
    // A rope with small flags on both sides of the board.
    m.rod(Vec3::new(-x, HIGH, 0.0), Vec3::new(x, HIGH, 0.0), 0.07, 5, DARK);
    for i in 0..9 {
        for side in [-1.0, 1.0] {
            let left = side * (6.6 + i as f32 * 0.76) - 0.3;
            let p = |dx: f32, y: f32| Vec3::new(left + dx, HIGH + y, 0.0);
            let paint = if i % 2 == 0 { color } else { CREAM };
            m.tri(p(0.0, 0.0), p(0.3, -0.95), p(0.6, 0.0), paint).tri(p(0.0, 0.0), p(0.6, 0.0), p(0.3, -0.95), paint);
        }
    }
    signs::board(&mut m, Vec3::new(0.0, HIGH, 0.2), (12.4, 2.5), Corner::Cut(0.5), (0.3, 0.18), CREAM, color);
    signs::write(&mut m, Face::Kanit, if ours { "KEEP IT OUT" } else { "PUSH IT HERE" }, Vec3::new(0.0, HIGH, 0.24), 1.7, 11.2, DARK);
    // The line, with an edge on both sides.
    let line = |m: &mut Shape, z: f32, wide: f32, color: Rgb| _ = m.floor((-HALF_ROAD, HALF_ROAD), (z - wide / 2.0, z + wide / 2.0), MARK, color);
    line(&mut m, 0.0, 1.5, color);
    line(&mut m, 0.95, 0.3, CREAM);
    line(&mut m, -0.95, 0.3, CREAM);
    m
}

/// A chevron on the road that points at -z.
fn chevron(color: Rgb) -> Shape {
    let mut m = Shape::new();
    let p = |x: f32, z: f32| Vec3::new(x, MARK, z);
    m.quad(p(-3.0, 2.0), p(0.0, 0.0), p(0.0, -1.5), p(-3.0, 0.5), color);
    m.quad(p(0.0, 0.0), p(3.0, 2.0), p(3.0, 0.5), p(0.0, -1.5), color);
    m
}

/// A flat ring on the road.
fn circle(inner: f32, outer: f32, sides: usize, color: Rgb) -> Shape {
    let mut m = Shape::new();
    let p = |i: usize, r: f32| {
        let a = i as f32 / sides as f32 * std::f32::consts::TAU;
        Vec3::new(a.cos() * r, 0.0, -a.sin() * r)
    };
    for i in 0..sides {
        m.quad(p(i, inner), p(i, outer), p(i + 1, outer), p(i + 1, inner), color);
    }
    m
}

/// Dimples and a stripe, as on the balls of a driving range, so that it can be seen to roll.
fn sphere() -> Shape {
    let mut m = Shape::new();
    m.sphere(Vec3::ZERO, Vec3::splat(RADIUS), (24, 36), |i, _| if i == 11 || i == 12 { STRIPE } else { CREAM });
    m.bend(0, |p| p);
    let count = 150;
    for i in 0..count {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
        if y.abs() < 0.2 {
            continue;
        }
        let (a, flat) = (i as f32 * 2.399_963, (1.0 - y * y).sqrt());
        let out = Vec3::new(flat * a.cos(), y, flat * a.sin());
        let mut dot = Shape::new();
        let p = |k: usize| Vec3::new((k as f32 / 8.0 * std::f32::consts::TAU).cos(), (k as f32 / 8.0 * std::f32::consts::TAU).sin(), 0.0) * RADIUS * 0.075;
        for k in 1..7 {
            dot.tri(p(0), p(k), p(k + 1), DIMPLE);
        }
        m.add(&dot, Transform::from_translation(out * RADIUS * 1.001).with_rotation(Quat::from_rotation_arc(Vec3::Z, out)));
    }
    m
}

fn build(
    mut commands: Commands,
    (game, look): (Res<Game>, Res<Look>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut paints: ResMut<Assets<StandardMaterial>>,
    props: Query<Entity, With<Prop>>,
    mut built: Local<Option<(Road, usize)>>,
) {
    let w = &game.world;
    let wants = w.tug.as_ref().map(|_| (w.road, team(w.me.into())));
    if *built == wants {
        return;
    }
    *built = wants;
    props.iter().for_each(|p| commands.entity(p).despawn());
    let Some((road, me)) = wants else { return };
    // Whoever pushes down the road defends the goal up the road.
    for (whose, side) in [(0, -1.0), (1, 1.0)] {
        let mut put = |shape: Shape, far: f32| {
            let s = MIDDLE + side * far;
            // -z is away from the middle.
            let place = Transform::from_translation(at(road, 0.0, 0.0, s)).with_rotation(lying(road, s, 0.0) * Quat::from_rotation_y(if side < 0.0 { std::f32::consts::PI } else { 0.0 }));
            commands.spawn((Prop, Mesh3d(meshes.add(shape.build())), MeshMaterial3d(look.ink.clone()), place));
        };
        put(goal(TEAMS[whose], whose == me), GOAL);
        put(barrier(), END);
        for far in [30.0, 90.0] {
            put(chevron(signs::fade(TEAMS[whose], 0x4A4160, 0.3)), far);
        }
    }
    let shade = StandardMaterial { base_color: Color::srgba(0.10, 0.06, 0.16, 0.0), unlit: true, alpha_mode: AlphaMode::Blend, ..default() };
    let shade = paints.add(shade);
    let circle = |inner: f32, outer: f32| circle(inner, outer, 40, CREAM);
    let ring = meshes.add(circle(3.0, 3.35).build());
    for mark in [Landing::Edge, Landing::Ring] {
        commands.spawn((Prop, Mesh3d(ring.clone()), MeshMaterial3d(look.ink.clone()), Transform::default(), mark, Visibility::Hidden));
    }
    commands.spawn((Prop, Mesh3d(meshes.add(circle(0.0, RADIUS).build())), MeshMaterial3d(shade), Transform::default(), Landing::Shadow, NotShadowCaster, Visibility::Hidden));
    commands.spawn((Prop, Arrow, Mesh3d(meshes.add(arrow_mesh(CREAM))), MeshMaterial3d(look.ink.clone()), Transform::default(), NotShadowCaster, Visibility::Hidden));
}

fn roll(
    mut commands: Commands,
    (game, look): (Res<Game>, Res<Look>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut giants: Query<(Entity, &mut Transform), With<Giant>>,
) {
    let w = &game.world;
    let (Some(tug), Some(middle)) = (&w.tug, middle(w)) else {
        giants.iter().for_each(|g| commands.entity(g.0).despawn());
        return;
    };
    let ball = tug.shown();
    let turned = Quat::from_rotation_z(-ball.x / RADIUS) * Quat::from_rotation_x(-ball.s / RADIUS);
    let place = Transform::from_translation(middle).with_rotation(facing(w.road, ball.s, 0.0) * turned);
    match giants.iter_mut().next() {
        Some((_, mut t)) => *t = place,
        None => drop(commands.spawn((Giant, Mesh3d(meshes.add(sphere().build())), MeshMaterial3d(look.ink.clone()), place))),
    }
}

/// The shadow grows and gets darker as the ball comes down, and the ring is around it when it is there.
fn landing(game: Res<Game>, mut marks: Query<(&Landing, &mut Transform, &mut Visibility, Option<&MeshMaterial3d<StandardMaterial>>)>, mut paints: ResMut<Assets<StandardMaterial>>) {
    let w = &game.world;
    let left = w.tug.as_ref().and_then(|t| falls(t, w.tick).filter(|_| t.game.over.is_none()).map(|left| (left * sim::TICK_RATE as f32 / NEXT as f32, t.height(w.tick as f32), t.shown().s)));
    for (mark, mut place, mut seen, paint) in &mut marks {
        seen.set_if_neq(if left.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((left, height, s)) = left else { continue };
        let near = (1.0 - height / 45.0).clamp(0.0, 1.0);
        let (size, up) = match mark {
            Landing::Edge => (1.0, 0.01),
            Landing::Ring => (1.0 + (CLOSES - 1.0) * left, 0.02),
            Landing::Shadow => (0.45 + 0.55 * near.max((1.0 - left) * 0.5), 0.03),
        };
        *place = Transform::from_translation(at(w.road, 0.0, MARK + up, s)).with_rotation(lying(w.road, s, 0.0)).with_scale(Vec3::new(size, 1.0, size));
        if let Some(mut paint) = paint.and_then(|p| paints.get_mut(&p.0)) {
            paint.base_color.set_alpha(0.25 + 0.5 * near);
        }
    }
}

fn arrow(game: Res<Game>, time: Res<Time>, mut arrows: Query<(&mut Transform, &mut Visibility), With<Arrow>>) {
    let w = &game.world;
    let spot = w.tug.as_ref().filter(|t| w.phase == Phase::Playing && t.game.over.is_none()).and_then(|tug| {
        let (ball, up) = (tug.shown(), falls(tug, w.tick));
        let far = (ball.s - w.car.s).abs();
        // Not in the way of the ball while it falls.
        (up.is_none_or(|left| left > sim::tug::FALLS) && (up.is_some() || far > 28.0)).then_some((ball, if up.is_some() { 1.2 } else { 2.0 * RADIUS + 1.6 }, far))
    });
    for (mut place, mut seen) in &mut arrows {
        seen.set_if_neq(if spot.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((ball, high, far)) = spot else { continue };
        let (t, size) = (time.elapsed_secs(), 1.4 + (far / 70.0).min(2.0));
        place.translation = at(w.road, ball.x, high + (t * 4.0).sin() * 0.25 * size, ball.s);
        place.rotation = Quat::from_rotation_y(t * 2.0);
        place.scale = Vec3::splat(size);
    }
}

/// What there was a frame ago, to notice a goal, and that the ball is down.
#[derive(Clone, Copy, Default)]
struct Was {
    goals: [u8; 2],
    up: bool,
    tick: u32,
    at: (f32, f32),
    aside: f32,
}

#[derive(Clone, Copy)]
enum News {
    /// Whose, and how far to the side.
    Goal(usize, f32),
    /// Where along the road.
    Down(f32),
    /// Out from between two cars, where it was.
    Slips(f32, f32),
}

impl Was {
    fn sees(&mut self, game: &Game) -> Option<News> {
        let w = &game.world;
        let now = w.tug.as_ref().map_or(Self::default(), |t| Self { goals: t.game.goals, up: t.game.is_up(w.tick), tick: w.tick, at: (t.shown().x, t.shown().s), aside: t.shown().vx.abs() });
        let was = std::mem::replace(self, now);
        // Not if this is another match, or a scene from earlier in it.
        if now.tick == 0 || was.tick == 0 || now.tick < was.tick || now.tick > was.tick + sim::TICK_RATE {
            return None;
        }
        let by = (0..2).find(|&i| now.goals[i] > was.goals[i]);
        if let Some(by) = by {
            Some(News::Goal(by, was.at.0))
        } else if was.up && !now.up {
            Some(News::Down(now.at.1))
        } else {
            (!now.up && now.aside > was.aside + 2.5).then_some(News::Slips(was.at.0, was.at.1))
        }
    }
}

/// Paper in the color of whoever scored, and dust where the ball comes down.
fn throw(game: Res<Game>, mut puffs: ResMut<Puffs>, mut was: Local<Was>) {
    let Some(news) = was.sees(&game) else { return };
    let road = game.world.road;
    match news {
        News::Goal(by, x) => {
            for i in 0..110 {
                let (out, turn, side) = (puffs.any_way(), puffs.chance() * 3.0, puffs.chance() * 2.0 - 1.0);
                // From where the ball was, and from both flagsticks.
                let from = if i % 2 == 0 { x } else { side.signum() * (HALF_ROAD + 0.5) };
                puffs.throw(Puff {
                    kind: puffs::Kind::Smoke,
                    at: at(road, from, 2.0 + side.abs() * 2.0, MIDDLE + GOAL * way(by)),
                    speed: Vec3::new(out.x * 9.0, 11.0 + out.y * 6.0, out.z * 9.0),
                    rise: -7.0,
                    drag: 1.1,
                    span: 2.6 + out.x.abs(),
                    size: (0.26, 0.2),
                    color: if i % 3 == 0 { CREAM } else { TEAMS[by] },
                    solid: 0.95,
                    turn,
                    ..default()
                });
            }
        }
        News::Slips(x, s) => {
            for _ in 0..12 {
                let (out, turn) = (puffs.any_way(), puffs.chance() * 3.0);
                puffs.throw(Puff { at: at(road, x, 0.5, s), speed: Vec3::new(out.x * 6.0, 1.0, out.z * 6.0), drag: 2.4, span: 0.8, size: (0.3, 1.0), solid: 0.5, turn, ..default() });
            }
        }
        News::Down(s) => {
            for i in 0..26 {
                let a = i as f32 / 26.0 * std::f32::consts::TAU;
                let (out, turn) = (Vec3::new(a.cos(), 0.0, a.sin()), puffs.chance() * 3.0);
                puffs.throw(Puff { at: at(road, 0.0, 0.3, s) + out * 2.0, speed: out * 11.0 + Vec3::Y * 1.5, drag: 2.6, span: 1.1, size: (0.5, 1.7), solid: 0.55, turn, ..default() });
            }
        }
    }
}

/// The same for the ears and the camera.
fn hear(mut game: ResMut<Game>, mut play: MessageWriter<Play>, mut was: Local<Was>) {
    let Some(news) = was.sees(&game).filter(|_| !game.film.is_rolling() && !game.paused) else { return };
    let far = (game.world.car.s - match news { News::Goal(by, _) => MIDDLE + GOAL * way(by), News::Down(s) | News::Slips(_, s) => s }).abs();
    match news {
        News::Goal(by, _) => {
            // The chord is only for those who scored.
            let ours = by == team(game.world.me.into());
            shots::holed().into_iter().take(1 + usize::from(ours)).for_each(|shot| _ = play.write(Play(shot)));
            game.jolt(0.6 / (1.0 + far / 40.0));
        }
        News::Slips(..) => _ = play.write(Play(shots::pop().placed(0.0, 1.0 / (1.0 + far / 30.0)))),
        News::Down(_) => {
            play.write(Play(shots::landing(1.6, 2.0).placed(0.0, 1.0 / (1.0 + far / 45.0))));
            game.jolt(0.9 / (1.0 + far / 15.0));
        }
    }
}
