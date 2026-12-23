//! The water in the bowl of Down the Drain. It comes and goes, and pushes what is in it: up the slope as it rises, and to
//! the drain as it falls. So everything on it shows which way that is: the edge, the foam that drifts along, and the
//! swirl, which is quicker the faster the water leaves.

use bevy::light::NotShadowCaster;
use sim::{
    BALL_RADIUS, Mode, Road, TICK_RATE,
    putt::{CUP_DEPTH, Rise},
};

use super::{
    ground::face,
    props::duck,
    shows::{Clear, NEAR, Within, pool},
    *,
};
use crate::{
    Game,
    art::Ink,
    epic::puffs::{self, Puff, Puffs},
    net::Session,
    scene::Ground,
};

/// How high the water stands after this many steps of a hole, 0..1, and how fast it rises, -1..1.
fn tide(ticks: u32) -> (f32, f32) {
    const PERIOD: f32 = 9.0;
    let a = ticks as f32 / TICK_RATE as f32 / PERIOD * TAU;
    (0.5 - 0.5 * a.cos(), a.sin())
}

/// How high above the bottom it stands at least and at most, in meters.
const LOW: f32 = 0.12;
const HIGH: f32 = 1.15;

/// The bowl: its middle, how far out it is level, how far out it ends, and how deep it is.
struct Bowl {
    middle: Vec3,
    inner: f32,
    outer: f32,
    deep: f32,
}

impl Bowl {
    fn of(hole: &Hole) -> Option<Self> {
        if theme(hole) != Theme::Bath {
            return None;
        }
        hole.rises.iter().find_map(|r| match *r {
            Rise::Cone { middle: (x, s), inner, outer, height } if height < 0.0 => {
                Some(Self { middle: at(x, hole.floor(hole.cup.0, hole.cup.1), s), inner, outer, deep: -height })
            }
            _ => None,
        })
    }

    /// How far out water reaches that stands this high above the bottom.
    fn edge(&self, high: f32) -> f32 {
        self.inner + (self.outer - self.inner) * high / self.deep
    }
}

/// How high the water in the bowl stands for everybody, in meters, if the hole that is on has any.
#[allow(dead_code)] // The sounds go by it.
pub fn level(w: &World) -> Option<f32> {
    let round = w.putt.as_ref().filter(|_| w.road == Road::PuttPalace)?;
    let bowl = Bowl::of(round.map())?;
    Some(bowl.middle.y + LOW + (HIGH - LOW) * tide(round.ticks(w.tick)).0)
}

#[derive(Component)]
pub enum Part {
    Surface,
    /// Light and dark in it, that turns.
    Swirl,
    /// Where it goes down.
    Funnel,
    Foam,
    /// A bit of foam that drifts along: how far out and at which angle, and how large.
    Fleck(f32, f32, f32),
    Duck,
    /// A ring around something that moves, with its number.
    Ring(usize),
}

/// How the meshes were made: this far out is their edge.
const MADE: f32 = 15.0;
const RINGS: usize = 14;
const FLECKS: i32 = 54;

/// What the water does between two pictures.
#[derive(Default)]
pub struct State {
    turned: f32,
    /// Where each ring is, and how old.
    rings: [(Vec3, f32); RINGS],
    next: usize,
    /// How far each of the players has moved in it since the last ring, first balls and then cars.
    since: Vec<(Vec3, f32)>,
    /// How high the duck jumps, and how fast.
    hop: (f32, f32),
    bubble: f32,
}

/// The rings, from fresh to nearly gone.
#[derive(Resource)]
pub struct Rings([Handle<Mesh>; 4]);

pub fn run(
    time: Res<Time>,
    game: Res<Game>,
    session: Res<Session>,
    fades: Option<Res<Rings>>,
    mut air: ResMut<Puffs>,
    mut state: Local<State>,
    mut parts: Query<(&mut Part, &mut Transform, &mut Visibility, &mut Mesh3d)>,
) {
    let w = &game.world;
    let Some(round) = w.putt.as_ref().filter(|_| w.road == Road::PuttPalace && w.mode == Mode::Golf) else { return };
    let Some(i) = putt::holes().iter().position(|h| theme(h) == Theme::Bath) else { return };
    let (Some(bowl), Some(fades)) = (Bowl::of(&putt::holes()[i]), fades) else { return };
    if round.hole.abs_diff(i) > 1 || game.paused {
        return;
    }
    let ticks = if round.hole == i { round.ticks(w.tick) } else { w.tick };
    let ((full, flow), dt) = (tide(ticks), time.delta_secs().min(0.05));
    let high = LOW + (HIGH - LOW) * full;
    let (top, edge) = (bowl.middle.y + high, bowl.edge(high));
    let falls = (-flow).max(0.0);
    let pull = 0.35 + 1.5 * falls;
    let it = &mut *state;
    it.turned += pull * dt * 0.8;
    let now = ticks as f32 / TICK_RATE as f32;
    let wide = edge / MADE;

    // Rings around whatever moves in it.
    let cars = std::iter::once((w.foot.map_or((w.car.x, w.car.s), |f| (f.x, f.s)), if w.foot.is_some() { 0.6 } else { 1.5 }))
        .chain(session.remotes.iter().map(|r| ((r.car.x, r.car.s), if r.foot.is_some() { 0.6 } else { 1.5 })));
    let balls = std::iter::once(w.ball.pos).chain(session.remotes.iter().map(|r| r.ball));
    let all: Vec<_> = balls
        .map(|b| (at(b.x, b.y - BALL_RADIUS, b.s), 0.9))
        .chain(cars.map(|((x, s), size)| (at(x, floor(x, s), s), size)))
        .collect();
    let new = it.since.len() != all.len();
    it.since.resize(all.len(), (Vec3::ZERO, 0.0));
    for (&(place, size), since) in all.iter().zip(&mut it.since) {
        let out = (place - bowl.middle).with_y(0.0).length();
        let wades = out < edge && place.y < top && out > CUP_RADIUS;
        let speed = if new || dt <= 0.0 { 0.0 } else { (place - since.0).with_y(0.0).length() / dt };
        since.0 = place;
        if !wades || speed > 60.0 {
            since.1 = -1.0;
            continue;
        }
        let enters = since.1 < 0.0;
        since.1 += speed * dt + dt * 0.4;
        if enters || since.1 > 1.3 {
            since.1 = 0.0;
            it.rings[it.next % RINGS] = (place.with_y(size), 0.001);
            it.next += 1;
            if speed > 2.5 {
                let n = (speed * size) as usize + if enters { 14 } else { 2 };
                quirks::burst(&mut air, place.with_y(top), n.min(34), 1.8 + speed * 0.3, 1.0 + speed * 0.16, quirks::FOAM);
            }
        }
    }
    for ring in it.rings.iter_mut().filter(|r| r.1 > 0.0) {
        ring.1 = if ring.1 > 1.0 { 0.0 } else { ring.1 + dt / 1.1 };
    }

    // It gurgles.
    let drain = bowl.middle.with_y(top);
    it.bubble -= dt * (0.5 + 2.0 * falls);
    if it.bubble < 0.0 {
        it.bubble = 0.16;
        let (way, more) = (air.any_way(), air.chance().abs());
        air.throw(Puff {
            kind: puffs::Kind::Smoke,
            at: drain + v(way.x * 1.5, 0.05 - 0.5 * falls, way.z * 1.5),
            speed: v(-way.z * 0.8, 0.9 + more, way.x * 0.8),
            rise: -0.8,
            drag: 0.4,
            span: 0.7 + 0.3 * more,
            size: (0.12, 0.3 + 0.25 * more),
            color: 0xE6FBFB,
            solid: 0.8,
            ..default()
        });
    }

    // Round and round near the edge, and over whatever comes at it.
    let angle = 0.21 * now + 0.5 * (now * 0.13).sin();
    let (sin, cos) = angle.sin_cos();
    let far = (edge - 2.0 - 1.2 * (now * 0.31).sin().abs()).min(edge - 1.6);
    let float = bowl.middle.with_y(top) + v(cos, 0.0, sin) * far;
    if it.hop.0 <= 0.0 && all.iter().any(|(p, size)| (*p - float).with_y(0.0).length() < 2.6 + size) {
        it.hop = (0.01, 9.0);
        quirks::burst(&mut air, float, 12, 5.0, 2.2, quirks::FOAM);
    }
    if it.hop.0 > 0.0 {
        it.hop.1 -= 14.0 * dt;
        it.hop.0 += it.hop.1 * dt;
        if it.hop.0 <= 0.0 {
            it.hop = (0.0, 0.0);
            it.rings[it.next % RINGS] = (float.with_y(1.0), 0.001);
            it.next += 1;
        }
    }

    for (mut part, mut t, mut there, mut mesh) in &mut parts {
        match &mut *part {
            Part::Surface => (t.translation, t.scale) = (bowl.middle.with_y(top), v(wide, 1.0, wide)),
            Part::Swirl => {
                (t.translation, t.scale) = (bowl.middle.with_y(top + 0.02), v(wide, 1.0, wide));
                t.rotation = Quat::from_rotation_y(-it.turned);
            }
            Part::Funnel => {
                let deep = 0.12 + 0.88 * falls;
                (t.translation, t.scale) = (bowl.middle.with_y(top), v(wide, deep * (CUP_DEPTH + high - 0.3), wide));
                t.rotation = Quat::from_rotation_y(-it.turned * 4.0);
            }
            Part::Foam => {
                let wobble = 1.0 + 0.004 * (now * 2.1).sin();
                (t.translation, t.scale) = (bowl.middle.with_y(top + 0.03), v(wide * wobble, 1.0, wide * wobble));
                t.rotation = Quat::from_rotation_y(-it.turned * 0.25);
            }
            Part::Fleck(r, a, size) => {
                let speed = (flow * 3.0 * (*r / edge).sqrt(), pull * 9.0 / (*r + 1.5));
                *r += speed.0 * dt;
                *a += speed.1 / *r * dt;
                // Gone down the drain, or washed up. The next one comes from the other end.
                if *r < CUP_RADIUS * 0.7 {
                    *r = edge - 0.3;
                } else if *r > edge - 0.3 {
                    *r = if flow > 0.0 { CUP_RADIUS + 0.4 } else { edge - 0.31 };
                }
                let (sin, cos) = a.sin_cos();
                let way = v(cos, 0.0, sin) * speed.0 + v(-sin, 0.0, cos) * speed.1;
                t.translation = bowl.middle.with_y(top + 0.04) + v(cos, 0.0, sin) * *r;
                t.rotation = Quat::from_rotation_y((-way.z).atan2(way.x));
                let grown = ((*r - 1.0) / 3.0).min((edge - *r) / 1.5 + 0.2).clamp(0.1, 1.0);
                t.scale = v((0.5 + way.length() * 0.6) * *size, 1.0, *size) * grown;
            }
            Part::Duck => {
                let along = Quat::from_rotation_y(-angle + (now * 0.37).sin() * 0.9 + it.hop.0 * 2.0);
                t.translation = float + Vec3::Y * ((now * 2.3).sin() * 0.06 + it.hop.0);
                t.rotation = along * Quat::from_rotation_z((now * 1.9).cos() * 0.08) * Quat::from_rotation_x((now * 1.4).sin() * 0.06);
            }
            Part::Ring(k) => {
                let (place, age) = it.rings[*k];
                there.set_if_neq(if age > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
                let grown = place.y * (0.8 + 1.7 * age.sqrt());
                (t.translation, t.scale) = (place.with_y(top + 0.05), v(grown, 1.0, grown));
                let fresh = &fades.0[((age * 4.0) as usize).min(3)];
                if mesh.0 != *fresh {
                    mesh.0 = fresh.clone();
                }
            }
        }
    }
}

// ----------------------------------------------------------------------- Shapes

/// A flat ring in many pieces, with its color by angle and distance.
fn disc(m: &mut Shape, rings: &[f32], sides: usize, wobble: impl Fn(usize, usize) -> f32, color: impl Fn(usize, usize) -> Option<Rgb>) {
    for (n, r) in rings.windows(2).enumerate() {
        for k in 0..sides {
            let p = |r: f32, n: usize, k: usize| {
                let (sin, cos) = (k as f32 / sides as f32 * TAU).sin_cos();
                v(cos, 0.0, sin) * r * wobble(n, k % sides)
            };
            if let Some(color) = color(n, k) {
                face(m, [p(r[0], n, k), p(r[0], n, k + 1), p(r[1], n + 1, k + 1), p(r[1], n + 1, k)], Vec3::Y, color);
            }
        }
    }
}

/// Arms that wind towards the middle.
fn arms(m: &mut Shape, n: usize, (from, to): (f32, f32), winds: f32, wide: f32, color: Rgb, deep: impl Fn(f32) -> f32) {
    const STEPS: usize = 26;
    for arm in 0..n {
        let p = |i: usize, side: f32| {
            let t = i as f32 / STEPS as f32;
            let r = from + (to - from) * t;
            let a = arm as f32 / n as f32 * TAU - winds * (1.0 - t).powf(1.6) + side * wide * (t * (1.0 - t) * 4.0 + 0.05);
            v(a.cos() * r, deep(r), a.sin() * r)
        };
        for i in 0..STEPS {
            face(m, [p(i, -0.5), p(i + 1, -0.5), p(i + 1, 0.5), p(i, 0.5)], Vec3::Y, color);
        }
    }
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: &Ground) {
    let Some(bowl) = putt::holes().iter().find_map(Bowl::of) else { return };
    let mut add = |mesh: Handle<Mesh>, top: bool, part: Part| {
        let there = Transform::from_translation(bowl.middle);
        commands.spawn((tag.clone(), Mesh3d(mesh), there, Visibility::default(), NotShadowCaster, Clear(top), part));
    };
    // Lighter where it is shallow.
    let mut m = Shape::new();
    let rings = [CUP_RADIUS, 4.0, 7.0, 10.0, 12.5, 14.2, MADE];
    disc(&mut m, &rings, 48, |_, _| 1.0, |n, _| Some([0x2A86B4, 0x2A86B4, 0x2E93BC, 0x37A3C4, 0x4BB8CC, 0x6CCFD4][n]));
    add(meshes.add(pool(&m, |p| 0.60 - 0.22 * (p.length() / MADE).powi(3))), false, Part::Surface);
    let mut m = Shape::new();
    arms(&mut m, 5, (CUP_RADIUS, MADE * 0.96), 2.6, 0.34, 0x9FE3E6, |_| 0.0);
    add(meshes.add(pool(&m, |p| 0.34 * (1.0 - (p.length() / MADE).powi(2)))), true, Part::Swirl);
    // One deep, to be stretched.
    let mut m = Shape::new();
    let sinks = |r: f32| -(1.0 - (r / CUP_RADIUS).min(1.0)).powf(0.7);
    for k in 0..24 {
        for (a, b) in [(0.35, 0.8), (0.8, 1.4), (1.4, CUP_RADIUS)] {
            let p = |r: f32, k: usize| {
                let (sin, cos) = (k as f32 / 24.0 * TAU).sin_cos();
                v(cos * r, sinks(r), sin * r)
            };
            face(&mut m, [p(a, k), p(a, k + 1), p(b, k + 1), p(b, k)], Vec3::Y, 0x3C9CC0);
        }
    }
    arms(&mut m, 4, (0.4, CUP_RADIUS + 0.2), 3.4, 0.5, 0xE6FBFB, |r| sinks(r) + 0.03);
    add(meshes.add(pool(&m, |_| 0.42)), true, Part::Funnel);
    // The foam along the edge, in bows.
    let mut m = Shape::new();
    let bow = |k: usize| 0.012 * (k as f32 / 96.0 * TAU * 16.0).sin() + 0.008 * (k as f32 / 96.0 * TAU * 7.0).sin();
    disc(&mut m, &[MADE * 0.962, MADE * 0.99, MADE * 1.004], 96, |n, k| 1.0 + if n < 2 { bow(k) } else { 0.0 }, |n, _| Some([0xD8F6F4, 0xFFFFFF][n]));
    add(meshes.add(pool(&m, |p| if p.length() < MADE * 0.975 { 0.35 } else { 0.95 })), true, Part::Foam);
    let mut m = Shape::new();
    face(&mut m, [v(0.0, 0.0, -0.17), v(0.2, 0.0, 0.0), v(0.0, 0.0, 0.17), v(-1.0, 0.0, 0.0)], Vec3::Y, 0xFFFFFF);
    let fleck = meshes.add(pool(&m, |p| if p.x < -0.5 { 0.0 } else { 0.85 }));
    for k in 0..FLECKS {
        let r = CUP_RADIUS + (bowl.inner - CUP_RADIUS) * rand(k, 701).sqrt();
        add(fleck.clone(), true, Part::Fleck(r, rand(k, 702) * TAU, 0.8 + 0.7 * rand(k, 703)));
    }
    let rings = [0.75, 0.55, 0.35, 0.15].map(|solid| {
        let mut m = Shape::new();
        disc(&mut m, &[0.86, 1.0], 28, |_, _| 1.0, |_, _| Some(0xFFFFFF));
        meshes.add(pool(&m, |_| solid))
    });
    for k in 0..RINGS {
        add(rings[0].clone(), true, Part::Ring(k));
    }
    // Felt that has just been under water.
    let mut m = Shape::new();
    let (low, high) = (bowl.edge(LOW), bowl.edge(HIGH) + 0.5);
    let y = |r: f32| (r - bowl.inner) / (bowl.outer - bowl.inner) * bowl.deep + 0.035;
    for k in 0..64 {
        for (a, b) in [(low - 0.4, high - 0.6), (high - 0.6, high)] {
            let p = |r: f32, k: usize| {
                let (sin, cos) = (k as f32 / 64.0 * TAU).sin_cos();
                v(cos * r, y(r).max(0.035), sin * r)
            };
            face(&mut m, [p(a, k), p(a, k + 1), p(b, k + 1), p(b, k)], Vec3::Y, 0x12493F);
        }
    }
    let wet = meshes.add(pool(&m, |p| if p.with_y(0.0).length() > high - 0.1 { 0.0 } else { 0.48 }));
    commands.spawn((tag.clone(), Mesh3d(wet), Transform::from_translation(bowl.middle), Visibility::default(), NotShadowCaster, Clear(false)));
    commands.insert_resource(Rings(rings));
    let mut m = Shape::new();
    duck(&mut m, 1.0);
    commands.spawn((tag.clone(), Mesh3d(meshes.add(m.build())), MeshMaterial3d(ink.clone()), Transform::from_translation(bowl.middle), Within(NEAR), Part::Duck));
}
