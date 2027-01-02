//! Tire smoke, for everybody: low puffs that open up and let the road through. Those who
//! bought some have it in color, and in one kind a dragon takes shape the longer a slide goes on.
//! It flies beside the car on the outside of the slide, low, so it hides neither road nor ball.

use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, prelude::*};
use std::f32::consts::{PI, TAU};

use super::{
    OTHERS,
    crowd::{Crowd, One},
    puffs::{self, Kind, Puff, Puffs},
    smooth,
};
use crate::{
    Game,
    art::{Rgb, Shape, Surface},
    audio::{Play, hidden, shows as sounds},
    dirt,
    net::{Session, view::{self, Ghost}},
    scene::{ACCENT, DARK, Eye, PAINT},
    settings::{Screen, Settings},
};

#[derive(Clone, Copy, Debug)]
pub struct Smoke {
    /// Without one it takes the color of the car.
    pub color: Option<Rgb>,
    pub dragon: bool,
}

impl Smoke {
    pub fn tint(self, paint: Rgb) -> Rgb {
        self.color.unwrap_or(paint)
    }
}

/// Puffs from each back wheel in a second, and the one of them that is on.
const RATE: f32 = 24.0;

/// One puff from a wheel that slides: how hard, 0..1, and what the car does meanwhile.
pub fn puff(puffs: &mut Puffs, wheel: Vec3, moving: Vec3, hard: f32, color: Option<Rgb>, shop: bool) {
    let (way, turn) = (puffs.any_way(), puffs.chance() * PI);
    let grown = 0.62 + 0.42 * hard + 0.16 * puffs.chance();
    puffs.throw(Puff {
        at: wheel + way * Vec3::new(0.14, 0.05, 0.14) + Vec3::Y * 0.16,
        speed: moving * 0.30 + way * Vec3::new(1.5, 0.3, 1.5) + Vec3::Y * 1.0,
        rise: -0.5,
        drag: 1.9,
        span: 0.72 + 0.22 * hard,
        size: (0.20, grown),
        color: color.unwrap_or(puffs::SMOKE),
        // What was paid for can be seen, and everybody can still see through it.
        solid: if color.is_some() { 0.80 } else { 0.62 },
        turn,
        shop,
        ..default()
    });
}

/// On dirt a wheel that slides digs: dust that stays behind, and clods that fly off where the tire throws them.
fn dig(puffs: &mut Puffs, wheel: Vec3, one: &One, hard: f32, (dust, clod): (Rgb, Rgb)) {
    let back = one.car.rotation * Vec3::Z;
    let (way, turn) = (puffs.any_way(), puffs.chance() * PI);
    puffs.throw(Puff {
        at: wheel + way * Vec3::new(0.12, 0.04, 0.12) + Vec3::Y * 0.14,
        speed: one.moving() * 0.55 + back * 1.5 * hard + way * Vec3::new(1.2, 0.3, 1.2) + Vec3::Y * 0.9,
        rise: -0.6,
        drag: 2.2,
        span: 0.60 + 0.35 * hard,
        size: (0.20, 0.60 + 0.55 * hard),
        color: dust,
        solid: 0.55,
        turn,
        ..default()
    });
    for _ in 0..3 {
        let (way, turn, size) = (puffs.any_way(), puffs.chance() * PI, 0.06 + 0.07 * puffs.chance());
        puffs.throw(Puff {
            at: wheel + Vec3::Y * 0.12,
            speed: one.moving() * 0.80 + back * (2.0 + 5.0 * hard) + Vec3::Y * (2.2 + 2.4 * hard) + way * Vec3::new(1.3, 0.9, 1.3),
            rise: -13.0,
            span: 0.50,
            size: (size, size * 0.8),
            color: clod,
            solid: 1.0,
            turn,
            ..default()
        });
    }
}

pub fn tires(time: Res<Time<Real>>, game: Res<Game>, settings: Res<Settings>, crowd: Res<Crowd>, mut puffs: ResMut<Puffs>, mut due: Local<[f32; OTHERS + 1]>) {
    let much = 0.45 + 0.55 * settings.effects.strength();
    let here = crowd.0.first().map_or(0.0, |me| me.s);
    for one in &crowd.0 {
        let due = &mut due[one.number().min(OTHERS)];
        if !one.seen || !(one.slides || one.wheelspin > 0.4) || (one.s - here).abs() > 160.0 {
            continue;
        }
        if game.world.quarry.is_some() {
            // Not up in the air.
            let road = game.world.road;
            let on = one.on_road(0.0, 0.0);
            let (x, s) = crate::track::on_road(road, on, one.s);
            if on.y > road.elevation(s) + road.floor(x, s) + 0.4 {
                continue;
            }
        }
        // At most a few at once, however long a frame took.
        *due = (*due + time.delta_secs().min(0.08) * game.pace() * RATE * much).min(3.0);
        while *due >= 1.0 {
            *due -= 1.0;
            let spec = one.kind.spec();
            let hard = (one.wheelspin * 0.6 + one.drift.abs() * 1.6).min(1.0);
            let color = one.wear.smoke().map(|s| s.tint(one.paint));
            // A bike has only one back wheel.
            let sides: &[f32] = if one.kind.is_bike() { &[0.0] } else { &[-1.0, 1.0] };
            for side in sides {
                let wheel = one.on_road(side * (spec.half_width - 0.1), spec.half_length * 0.66);
                // Smoke that was paid for is seen everywhere.
                if game.world.road.is_dirt() && color.is_none() {
                    let (x, s) = crate::track::on_road(game.world.road, wheel, one.s);
                    dig(&mut puffs, wheel, one, hard, dirt::flies(game.world.road, x, s));
                    continue;
                }
                puff(&mut puffs, wheel, one.moving(), hard, color, false);
            }
        }
    }
}

// ----------------------------------------------------------------- Dragon

const JADE: Rgb = 0x3FAE7C;
const BELLY: Rgb = 0xF2E3B0;
/// Pieces of its body between the head and the tail, and how far apart they are.
const RINGS: usize = 13;
const APART: f32 = 0.36;
/// Its head, its jaw, the front legs, the body and the tail.
pub const PARTS: usize = RINGS + 4;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn head() -> Shape {
    let mut m = Shape::new();
    m.surface(Surface::Lit);
    m.blob(v(0.0, 0.05, 0.02), v(0.27, 0.23, 0.33), 0.0, 0, JADE);
    // A long snout with two bumps for a nose.
    m.blob(v(0.0, -0.01, -0.38), v(0.19, 0.125, 0.34), 0.0, 0, JADE);
    m.lit();
    for side in [-1.0, 1.0] {
        m.blob(v(side * 0.085, 0.085, -0.62), v(0.062, 0.055, 0.07), 0.0, 0, JADE);
        m.blob(v(side * 0.09, 0.105, -0.675), v(0.022, 0.022, 0.018), 0.0, 0, DARK);
        // Brows that mean it.
        m.rod(v(side * 0.06, 0.225, -0.24), v(side * 0.27, 0.34, 0.02), 0.045, 6, ACCENT);
        m.rod(v(side * 0.15, 0.22, 0.12), v(side * 0.24, 0.44, 0.40), 0.045, 6, PAINT);
        m.rod(v(side * 0.24, 0.44, 0.40), v(side * 0.21, 0.56, 0.66), 0.028, 6, PAINT);
        // Whiskers in the wind.
        m.rod(v(side * 0.15, 0.0, -0.56), v(side * 0.42, 0.05, -0.25), 0.016, 5, ACCENT);
        m.rod(v(side * 0.42, 0.05, -0.25), v(side * 0.50, -0.02, 0.22), 0.011, 5, ACCENT);
        // A mane.
        for i in 0..3 {
            let y = 0.18 - i as f32 * 0.14;
            m.tri(v(side * 0.24, y + 0.09, 0.08), v(side * 0.24, y - 0.07, 0.08), v(side * 0.40, y + 0.03, 0.52), ACCENT);
            m.tri(v(side * 0.24, y - 0.07, 0.08), v(side * 0.24, y + 0.09, 0.08), v(side * 0.40, y + 0.03, 0.52), ACCENT);
        }
        // Teeth.
        for i in 0..3 {
            let z = -0.62 + i as f32 * 0.13;
            m.column(v(side * 0.12, -0.085, z), -0.075, (0.028, 0.0), 5, PAINT);
        }
    }
    m.glowing();
    for side in [-1.0, 1.0] {
        m.blob(v(side * 0.165, 0.15, -0.175), v(0.066, 0.062, 0.075), 0.0, 0, 0xFFD23F);
        m.blob(v(side * 0.192, 0.15, -0.225), v(0.024, 0.052, 0.036), 0.0, 0, DARK);
    }
    m
}

fn jaw() -> Shape {
    let mut m = Shape::new();
    m.surface(Surface::Lit).blob(v(0.0, -0.03, -0.27), v(0.155, 0.06, 0.31), 0.0, 0, JADE);
    m.lit().blob(v(0.0, 0.005, -0.27), v(0.115, 0.045, 0.24), 0.0, 0, 0x8A3B4C);
    for side in [-1.0, 1.0] {
        m.column(v(side * 0.10, 0.0, -0.48), 0.08, (0.026, 0.0), 5, PAINT);
    }
    // A goatee.
    m.tri(v(-0.05, -0.07, -0.42), v(0.05, -0.07, -0.42), v(0.0, -0.27, -0.25), ACCENT);
    m.tri(v(0.05, -0.07, -0.42), v(-0.05, -0.07, -0.42), v(0.0, -0.27, -0.25), ACCENT);
    m
}

fn ring() -> Shape {
    let mut m = Shape::new();
    m.surface(Surface::Lit).blob(Vec3::ZERO, v(0.235, 0.235, 0.33), 0.0, 0, JADE);
    m.lit().blob(v(0.0, -0.075, 0.0), v(0.175, 0.185, 0.29), 0.0, 0, BELLY);
    let (a, b, tip) = (v(0.0, 0.17, -0.17), v(0.0, 0.17, 0.17), v(0.0, 0.41, 0.20));
    for x in [-0.05, 0.05] {
        let (p, q) = (a + Vec3::X * x, b + Vec3::X * x);
        if x < 0.0 { m.tri(p, tip, q, ACCENT) } else { m.tri(p, q, tip, ACCENT) };
    }
    m
}

fn legs() -> Shape {
    let mut m = ring();
    for side in [-1.0, 1.0] {
        let (hip, knee, foot) = (v(side * 0.19, -0.05, 0.0), v(side * 0.40, -0.10, 0.16), v(side * 0.42, -0.31, -0.03));
        m.surface(Surface::Lit).rod(hip, knee, 0.075, 7, JADE).rod(knee, foot, 0.055, 7, JADE).lit();
        m.blob(foot, v(0.085, 0.05, 0.10), 0.0, 0, JADE);
        for i in -1..=1 {
            m.rod(foot, foot + v(i as f32 * 0.07, -0.06, -0.17), 0.020, 5, PAINT);
        }
    }
    m
}

fn tail() -> Shape {
    let mut m = Shape::new();
    for (turn, long) in [(-0.55_f32, 0.62), (0.0, 0.88), (0.55, 0.62)] {
        let tip = v(0.0, turn.sin() * long, turn.cos() * long);
        let side = v(0.0, turn.cos(), -turn.sin()) * 0.13;
        let middle = tip * 0.45;
        for x in [-0.03, 0.03] {
            let (p, q) = (middle + side + Vec3::X * x, middle - side + Vec3::X * x);
            if x > 0.0 {
                m.tri(Vec3::ZERO, q, p, ACCENT).tri(q, tip, p, ACCENT);
            } else {
                m.tri(Vec3::ZERO, p, q, ACCENT).tri(p, tip, q, ACCENT);
            }
        }
    }
    m
}

/// Its shapes, made for the first one that anybody sees.
#[derive(Resource, Default)]
pub struct Hatchery(Vec<Handle<Mesh>>);

pub fn hatch<M: Material>(commands: &mut Commands, meshes: &mut Assets<Mesh>, eggs: &mut Hatchery, ink: &Handle<M>, layer: usize) -> Vec<Entity> {
    if eggs.0.is_empty() {
        eggs.0 = [head(), jaw(), legs(), ring(), tail()].map(|m| meshes.add(m.build())).to_vec();
    }
    (0..PARTS).map(|i| {
        let mesh = match i {
            0..3 => i,
            _ if i == PARTS - 1 => 4,
            _ => 3,
        };
        let bundle = (Mesh3d(eggs.0[mesh].clone()), MeshMaterial3d(ink.clone()), Transform::from_scale(Vec3::ZERO));
        commands.spawn((bundle, Visibility::Hidden, NotShadowCaster, RenderLayers::layer(layer))).id()
    }).collect()
}

/// Where a part goes. `path` is the way it flies, in meters back from the head, `grown` how much
/// of it is there, 0..1, and `open` its mouth.
pub fn coil(part: usize, path: impl Fn(f32) -> Vec3, grown: f32, open: f32) -> Transform {
    let size = 0.40 + 0.46 * grown;
    let along = |u: f32| {
        let (here, ahead) = (path(u), path(u - 0.12));
        Transform::from_translation(here).looking_to((ahead - here).normalize_or(Vec3::NEG_Z), Vec3::Y).with_scale(Vec3::splat(size))
    };
    let there = |u: f32| ((grown * (RINGS + 2) as f32 * APART * 1.05 - u) / 0.6).clamp(0.0, 1.0);
    let ring = |i: usize| {
        let u = (0.42 + i as f32 * APART) * size;
        // Thin behind the head, thick at the shoulders, and thin again.
        let t = i as f32 / RINGS as f32;
        let thick = 0.72 + 0.42 * (t * PI * 1.15).sin().max(0.0) - 0.42 * t * t;
        let mut place = along(u);
        place.scale *= Vec3::new(thick, thick, 1.0) * there(u);
        place
    };
    match part {
        0 => along(0.0) * Transform::from_rotation(Quat::from_rotation_x(open * 0.30)),
        1 => along(0.0) * Transform::from_translation(v(0.0, -0.10, -0.08)).with_rotation(Quat::from_rotation_x(-0.06 - open * 0.62)),
        2 => ring(2),
        _ if part == PARTS - 1 => {
            // At whatever is the end of it so far.
            let most = (0.42 + RINGS as f32 * APART) * size;
            along((grown * (RINGS + 2) as f32 * APART * 1.05).min(most) - 0.10)
        }
        // The legs are on the third.
        _ => ring(if part - 3 < 2 { part - 3 } else { part - 2 }),
    }
}

/// What a dragon knows of the slide that it lives on.
#[derive(Default)]
pub struct Life {
    parts: Vec<Entity>,
    /// Seconds of the slide so far. It goes down again faster than it went up.
    held: f32,
    /// Which side of the car it is on, -1..1.
    side: f32,
    /// Seconds since it roared.
    roar: f32,
    roared: bool,
}

/// Seconds of a slide until it is all there, and until it opens its mouth.
const GROWN: f32 = 2.4;
const ROARS: f32 = 2.9;

pub fn dragons(
    mut commands: Commands,
    (time, screen): (Res<Time<Real>>, Res<State<Screen>>),
    (game, session, settings, crowd): (Res<Game>, Res<Session>, Res<Settings>, Res<Crowd>),
    skins: Res<super::Skins>,
    mut eggs: ResMut<Hatchery>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ghosts: ResMut<Assets<Ghost>>,
    mut puffs: ResMut<Puffs>,
    mut play: MessageWriter<Play>,
    eye: Single<&Transform, With<Eye>>,
    mut parts: Query<(&mut Transform, &mut Visibility), Without<Eye>>,
    mut lives: Local<[Life; OTHERS + 1]>,
) {
    let dt = time.delta_secs().min(0.05) * game.pace();
    let calm = settings.effects.strength();
    let t = game.world.time;
    for (i, life) in lives.iter_mut().enumerate() {
        let one = crowd.0.iter().find(|o| o.number() == i && o.wear.smoke().is_some_and(|s| s.dragon));
        let slides = one.is_some_and(|o| o.slides && o.seen);
        life.held = if slides { (life.held + dt).min(20.0) } else { (life.held.min(GROWN) - dt * 3.2).max(0.0) };
        let grown = smooth(0.35, GROWN, life.held);
        let Some(one) = one.filter(|_| grown > 0.0) else {
            life.roared = false;
            life.roar = 9.0;
            for part in &life.parts {
                if let Ok((_, mut visible)) = parts.get_mut(*part) {
                    visible.set_if_neq(Visibility::Hidden);
                }
            }
            continue;
        };
        if life.parts.is_empty() {
            life.parts = hatch(&mut commands, &mut meshes, &mut eggs, &skins.dragons[i], 0);
            continue;
        }
        // Out of the way of whoever has it right in front of them.
        let far = eye.translation.distance(one.car.translation);
        let solid = if one.other.is_some() { smooth(4.0, 22.0, far) } else { 1.0 } * (0.40 + 0.55 * grown);
        let want = if one.drift > 0.0 { -1.0 } else { 1.0 };
        if slides {
            // Round the back of the car when the slide changes sides.
            life.side = if life.held < 0.4 { want } else { life.side + (want - life.side) * (dt * 5.0).min(1.0) };
        }
        life.roar += dt;
        if life.held > ROARS && slides && (!life.roared || life.roar > 4.5) {
            (life.roared, life.roar) = (true, 0.0);
            let who = one.other.and_then(|i| session.remotes.get(i)).map(|r| r.id);
            if *screen.get() == Screen::Playing && (who.is_none() || who != hidden(&game)) {
                let to = one.car.translation - eye.translation;
                let loud = if one.other.is_none() { 1.0 } else { 0.7 / (1.0 + (far / 45.0).powi(2)) };
                play.write(Play(sounds::growl().placed(to.dot(eye.right().as_vec3()) / far.max(1.0) * 0.6, loud)));
            }
        }
        let open = (life.roar / 0.15).min(1.0) * smooth(1.1, 0.8, life.roar);
        let path = beside(one, life.side, t, calm.max(0.35));
        // Whoever looks for their ball looks right through it.
        let ball = crowd.0.first().and_then(|me| me.ball).map(|b| (b - eye.translation).normalize_or_zero());
        let covers = ball.map_or(0.0, |ball| {
            let near = |u: f32| (path(u) - eye.translation).normalize_or_zero().dot(ball).clamp(-1.0, 1.0).acos();
            smooth(0.17, 0.07, (0..5).map(|i| near(i as f32 * 1.1)).fold(9.0, f32::min))
        });
        view::thin(&mut ghosts, &MeshMaterial3d(skins.dragons[i].clone()), solid * (1.0 - 0.72 * covers));
        if open > 0.6 && calm > 0.5 && puffs.chance() > 0.0 {
            let (mouth, on) = (path(-0.6), (path(-0.7) - path(-0.4)).normalize_or(Vec3::NEG_Z));
            let (way, turn) = (puffs.any_way(), puffs.chance() * PI);
            puffs.throw(Puff {
                kind: Kind::Spark,
                at: mouth,
                speed: one.moving() + (on * 7.0 + way * 1.8 + Vec3::Y * 0.8),
                span: 0.32,
                size: (0.22, 0.05),
                color: 0xFF9A2E,
                solid: 0.95,
                turn,
                ..default()
            });
        }
        for (n, part) in life.parts.iter().enumerate() {
            let Ok((mut place, mut visible)) = parts.get_mut(*part) else { continue };
            *place = coil(n, &path, grown, open);
            visible.set_if_neq(if place.scale.x > 0.01 { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

/// The way it flies: beside the back of the car, on the outside of the slide, and waving.
fn beside(one: &One, side: f32, t: f32, wild: f32) -> impl Fn(f32) -> Vec3 {
    let spec = one.kind.spec();
    let on = one.moving().normalize_or(one.car.rotation * Vec3::NEG_Z);
    let right = on.cross(Vec3::Y).normalize_or(Vec3::X);
    // How far the tail of the car hangs out.
    let out = spec.half_width + spec.half_length * one.drift.abs().min(1.2).sin() * 0.8 + 0.75;
    let head = one.car.translation + right * side * out + on * (spec.half_length + 0.9);
    move |u: f32| {
        let loose = (u / 1.6).clamp(0.0, 1.0);
        let wave = (u * 1.9 - t * 8.5).sin() * 0.30 * loose * wild;
        let bob = (u * 1.35 - t * 6.5).cos() * 0.16 * wild;
        // The tail comes in behind the car, where the smoke is.
        head - on * u + right * (wave - side * loose * u * 0.10) + Vec3::Y * (0.78 + bob - (u * 0.07).min(0.35))
    }
}

/// On the turntable it chases the car around: `turn` is how far the car is turned.
pub fn round(turn: f32, r: f32, t: f32) -> impl Fn(f32) -> Vec3 {
    move |u: f32| {
        let a = -turn + 0.35 + u / r;
        let out = r + (u * 1.9 - t * 5.0).sin() * 0.22;
        v((a + TAU).sin() * out, 0.85 + (u * 1.35 - t * 4.0).cos() * 0.20, a.cos() * out)
    }
}
