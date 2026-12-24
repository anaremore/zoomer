//! Two balls that do something: a comet with a tail that grows with its speed, and a disco ball
//! that throws spots over the road. Their light is an ordinary one of the engine, and
//! `living.wesl` makes of it what belongs to them.

use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, prelude::*};
use sim::BALL_RADIUS;
use std::f32::consts::{PI, TAU};

use super::{
    OTHERS,
    crowd::Crowd,
    puffs::{Kind, Puff, Puffs},
};
use crate::{
    Game,
    art::{Rgb, Shape, scatter},
    net::view::{self, Ghost},
    scene::{BallMesh, Eye, Look},
    settings::Settings,
    trim::mix,
};

/// Hulls of flame around a comet, one in the other. The hottest is the shortest, and outside.
pub const HULLS: usize = 3;

/// Tongues that lie around the ball and point back, which is +z. One long and one around, and
/// open behind, so that the ball can always be seen through the middle.
pub fn hull(which: usize, color: Rgb) -> Shape {
    let tone = [mix(color, 0x5A0F3C, 0.45), color, mix(color, 0xFFF0C8, 0.62)][which];
    let (r, long, count) = [(1.03, 1.0, 9), (1.10, 0.66, 8), (1.17, 0.34, 7)][which];
    let mut m = Shape::new();
    m.glowing();
    for i in 0..count {
        let a = (i as f32 + 0.5) / count as f32 * TAU;
        let wide = PI / count as f32 * 1.12;
        let end = long * (0.62 + 0.38 * scatter(i, 610 + which as i32));
        let p = |turn: f32, out: f32, z: f32| Vec3::new((a + turn * wide).cos() * out, (a + turn * wide).sin() * out, z);
        // Around the front of the ball, along its side, and off to a point that curls.
        // The front of it hardly moves when the tail gets longer.
        let rows = [(1.0, r * 0.80, -0.055), (1.0, r * 0.98, -0.02), (0.92, r, 0.05), (0.55, r * 0.93, 0.42 * end), (0.0, r * 0.80, end)];
        for (at, two) in rows.windows(2).enumerate() {
            let ((w0, r0, z0), (w1, r1, z1)) = (two[0], two[1]);
            let curl = if at == 3 { 0.7 } else { 0.0 };
            let (a0, b0, a1, b1) = (p(-w0, r0, z0), p(w0, r0, z0), p(-w1 + curl, r1, z1), p(w1 + curl, r1, z1));
            // From both sides.
            m.quad(a0, b0, b1, a1, tone);
            m.quad(b0, a0, a1, b1, tone);
        }
    }
    m
}

/// How a hull sits around a ball that flies `on`, with a tail of so many meters.
pub fn around(which: usize, on: Vec3, long: f32, t: f32) -> Transform {
    let turn = t * [1.5, -2.1, 2.9][which] + which as f32;
    let lick = 1.0 + 0.09 * (t * [9.0, 12.0, 15.0][which]).sin();
    Transform::default()
        .looking_to(on, if on.y.abs() > 0.9 { Vec3::X } else { Vec3::Y })
        .with_scale(Vec3::new(BALL_RADIUS, BALL_RADIUS, 1.0))
        * Transform::from_rotation(Quat::from_rotation_z(turn)).with_scale(Vec3::new(1.0, 1.0, long * lick))
}

/// For the shader: what kind of light it is, and it adds how far that shines in hundreds of meters. See `from_balls`.
const SPOTS: f32 = 1.0;
const POOL: f32 = 2.0;

pub fn light(disco: bool, color: Rgb, strong: f32, range: f32) -> PointLight {
    PointLight {
        color: Color::srgb_u8((color >> 16) as u8, (color >> 8) as u8, color as u8),
        // The engine spreads it over a whole sphere.
        intensity: strong * 4.0 * PI,
        range: crate::shade::REACH,
        radius: if disco { SPOTS } else { POOL } + range / 100.0,
        shadow_maps_enabled: false,
        ..default()
    }
}

/// How a disco ball hangs there, whatever way it rolls.
pub fn slowly(t: f32) -> Quat {
    Quat::from_rotation_y(t * 0.55)
}

/// What one ball has with it.
#[derive(Default)]
pub struct Kit {
    made: Option<(bool, Rgb)>,
    light: Option<Entity>,
    hulls: Vec<Entity>,
    /// Which way it flew last.
    on: Vec3,
    long: f32,
    was: Vec3,
    due: f32,
}

pub fn shine(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (game, settings, look, crowd): (Res<Game>, Res<Settings>, Res<Look>, Res<Crowd>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut puffs: ResMut<Puffs>,
    eye: Single<&Transform, (With<Eye>, Without<BallMesh>, Without<view::Ball>)>,
    mut own: Single<&mut Transform, (With<BallMesh>, Without<view::Ball>)>,
    mut others: Query<(&view::Ball, &mut Transform, &MeshMaterial3d<Ghost>), Without<BallMesh>>,
    mut lights: Query<&mut PointLight>,
    mut places: Query<(&mut Transform, &mut Visibility), (Without<Eye>, Without<BallMesh>, Without<view::Ball>)>,
    mut kits: Local<[Kit; OTHERS + 1]>,
) {
    let calm = settings.effects.strength();
    let (t, dt) = (game.world.time, time.delta_secs().min(0.05) * game.pace());
    for (i, kit) in kits.iter_mut().enumerate() {
        let one = crowd.0.iter().find(|o| o.number() == i);
        let want = one.and_then(|o| o.wear.has("ball_disco").then_some((true, o.color)).or(o.wear.has("ball_comet").then_some((false, o.color))));
        if kit.made != want {
            for old in kit.hulls.drain(..).chain(kit.light.take()) {
                commands.entity(old).despawn();
            }
            kit.made = want;
            let Some((disco, color)) = want else { continue };
            kit.light = Some(commands.spawn((light(disco, color, 0.0, 1.0), Transform::default(), Visibility::Hidden)).id());
            let skin = one.and_then(|o| o.guest).and_then(|g| others.iter().find(|b| b.0.0 == g)).map(|b| b.2.0.clone());
            for h in (0..HULLS).filter(|_| !disco) {
                let mesh = Mesh3d(meshes.add(hull(h, color).build()));
                let mut it = commands.spawn((mesh, Transform::default(), Visibility::Hidden, NotShadowCaster));
                // It thins out with the ball that it belongs to.
                match &skin {
                    Some(skin) => it.insert(MeshMaterial3d(skin.clone())),
                    None => it.insert(MeshMaterial3d(look.ink.clone())),
                };
                kit.hulls.push(it.id());
            }
            continue;
        }
        let (Some((disco, color)), Some(one)) = (kit.made, one) else { continue };
        let there = one.ball.filter(|b| b.distance(eye.translation) < 420.0);
        let mut show = |entity: Entity, at: Option<Transform>| {
            let Ok((mut place, mut visible)) = places.get_mut(entity) else { return };
            if let Some(at) = at {
                *place = at;
            }
            visible.set_if_neq(if at.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        };
        let Some(ball) = there else {
            kit.hulls.iter().chain(&kit.light).for_each(|e| show(*e, None));
            continue;
        };
        let speed = (one.ball_speed / 70.0).clamp(0.0, 1.0);
        if let Some(mut light) = kit.light.and_then(|l| lights.get_mut(l).ok()) {
            let (strong, range) = if disco { (0.62 * (0.45 + 0.55 * calm), 17.0) } else { (0.35 + 0.55 * speed, 5.0 + 7.0 * speed) };
            // For the others it is fainter, as their balls are.
            let strong = strong * if one.other.is_some() { 0.7 } else { 1.0 };
            *light = self::light(disco, color, strong, range);
        }
        if let Some(entity) = kit.light {
            show(entity, Some(Transform::from_translation(ball + Vec3::Y * if disco { 1.3 } else { 0.7 })));
        }
        if disco {
            // It hangs as if from a ceiling, and turns.
            let turn = slowly(t * (0.4 + 0.6 * calm));
            match one.guest {
                Some(g) => _ = others.iter_mut().filter(|b| b.0.0 == g).map(|mut b| b.1.rotation = turn).count(),
                None => own.rotation = turn,
            }
            continue;
        }
        let moved = ball - kit.was;
        kit.was = ball;
        if moved.length() > 0.02 && moved.length() < 12.0 {
            kit.on = kit.on.lerp(moved.normalize(), (dt * 9.0).min(1.0));
        }
        // One that lies there burns like a candle.
        let quick = super::smooth(0.05, 0.22, speed);
        let on = Vec3::NEG_Y.slerp(kit.on.normalize_or(Vec3::NEG_Y), quick).normalize_or(Vec3::NEG_Y);
        // Never as far back as the camera.
        let most = (ball.distance(eye.translation) * 0.42).max(1.6);
        let long = (1.9 + 12.5 * speed.powf(1.3) * (0.5 + 0.5 * calm)).min(most);
        kit.long += (long - kit.long) * (dt * 5.0).min(1.0);
        for (h, entity) in kit.hulls.iter().enumerate() {
            show(*entity, Some(Transform::from_translation(ball) * around(h, on, kit.long, t)));
        }
        kit.due = (kit.due + dt * 26.0 * speed * calm).min(2.0);
        while kit.due >= 1.0 {
            kit.due -= 1.0;
            let (way, turn) = (puffs.any_way(), puffs.chance() * PI);
            puffs.throw(Puff {
                kind: Kind::Spark,
                at: ball - on * kit.long * 0.6 + way * 0.7,
                speed: on * one.ball_speed * 0.35 + way * 2.5 + Vec3::Y,
                span: 0.55,
                size: (0.26, 0.04),
                color: mix(color, 0xFFF0C8, 0.35),
                solid: 0.95,
                turn,
                ..default()
            });
        }
    }
}

/// The hulls for the shop.
pub fn kindle<M: Material>(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<M>, color: Rgb, layer: usize) -> Vec<Entity> {
    (0..HULLS).map(|h| {
        let mesh = Mesh3d(meshes.add(hull(h, color).build()));
        commands.spawn((mesh, MeshMaterial3d(ink.clone()), Transform::default(), NotShadowCaster, RenderLayers::layer(layer))).id()
    }).collect()
}
