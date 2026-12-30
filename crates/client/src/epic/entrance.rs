//! Grand entrances: how a car gets to its place on the grid while the introduction runs. By then
//! the round has a car standing there, and here it is only drawn somewhere else. All of it follows
//! from the seconds since the introduction began, so nothing has to be kept in step, and whoever
//! skips that has their car in place at once. It is over long before the lights come on.

use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, prelude::*};
use sim::CarKind;
use std::f32::consts::{PI, TAU};

use super::puffs::{Kind, Puff, Puffs};
use crate::{
    Game,
    art::{Ink, Rgb, Shape, Surface, scatter},
    audio::{Play, shows as sounds},
    net::{Session, Status, view},
    scene::{ACCENT, DARK, Eye, GLASS, Look, PAINT, PlayerCar},
    settings::{Screen, Settings},
    tuning::{Lows, down},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entrance {
    Helicopter,
    Bats,
    Lift,
}

pub static HELICOPTER: Entrance = Entrance::Helicopter;
pub static BATS: Entrance = Entrance::Bats;
pub static LIFT: Entrance = Entrance::Lift;

/// Seconds until a car stands, and until the last piece of the show is gone.
const DOWN: f32 = 2.7;
pub const OVER: f32 = 5.2;
const BATS_EACH: usize = 26;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn part(t: f32, from: f32, to: f32) -> f32 {
    super::smooth(from, to, t)
}

/// Whether anybody makes one now, which the camera has to know.
#[derive(Resource, Default)]
pub struct Arrivals(pub bool);

pub fn expect(game: Res<Game>, settings: Res<Settings>, session: Res<Session>, mut any: ResMut<Arrivals>) {
    let theirs = session.room.iter().filter(|_| session.status == Status::Playing).flat_map(|r| &r.players);
    // Everybody rolls in fast in Cut Up.
    let now = game.intro().is_some() && !game.world.is_cut_up()
        && (settings.worn(game.world.own_kind()).wear.entrance().is_some() || theirs.into_iter().any(|p| p.wear.entrance().is_some()));
    if any.0 != now {
        any.0 = now;
    }
}

impl Entrance {
    /// Where the car is, from its place on the grid.
    pub fn car(self, t: f32, slot: usize, height: f32) -> Transform {
        let bounce = |since: f32| if since > 0.0 { (since * 15.0).sin().abs() * (-since * 6.0).exp() * 0.16 } else { 0.0 };
        match self {
            Entrance::Helicopter => {
                let left = 1.0 - (t / DOWN).clamp(0.0, 1.0);
                // Slower and slower, then the last bit in one go.
                let high = 11.0 * left.powf(1.5);
                let sway = (t * 2.6 + slot as f32).sin() * 0.07 * left.sqrt();
                Transform::from_xyz(sway * 2.0, high + bounce(t - DOWN), 0.0)
                    .with_rotation(Quat::from_rotation_z(-sway) * Quat::from_rotation_y((t * 1.3).sin() * 0.28 * left) * Quat::from_rotation_x(0.05 * left))
            }
            Entrance::Bats => {
                let grown = part(t, 1.55, 1.85);
                let over = 1.0 + 0.10 * (grown * PI).sin();
                Transform::from_xyz(0.0, bounce(t - 1.85), 0.0).with_scale(Vec3::splat((grown * over).max(1e-4)))
            }
            Entrance::Lift => {
                let left = 1.0 - part(t, 0.75, DOWN);
                Transform::from_xyz(0.0, -(height + 0.5) * left + bounce(t - DOWN) * 0.5, 0.0)
            }
        }
    }

    /// What comes with it, each piece around the place where the car will stand.
    fn pieces(self, kind: CarKind, slot: usize, color: Rgb) -> Vec<Shape> {
        let spec = kind.spec();
        match self {
            Entrance::Helicopter => vec![helicopter(color), rotor(3.3), rotor(0.62), ropes(kind, long(slot))],
            Entrance::Bats => {
                let bat = bat();
                vec![bat; BATS_EACH]
            }
            Entrance::Lift => {
                let (w, l) = (spec.half_width + 0.42, spec.half_length + 0.42);
                let mut pit = Shape::new();
                pit.glowing().floor((-w, w), (-l, l), 0.030, 0x100B1E);
                let mut plate = Shape::new();
                plate.floor((-w, w), (-l, l), 0.0, 0x6A5D86);
                for i in 0..6 {
                    let z = -l + (i as f32 + 0.5) / 6.0 * l * 2.0;
                    plate.floor((-w * 0.9, w * 0.9), (z - 0.05, z + 0.05), 0.004, 0x857A9E);
                }
                vec![pit, hazard(w, l), plate, lamps(w, l)]
            }
        }
    }

    /// Where such a piece is.
    fn piece(self, i: usize, t: f32, slot: usize, kind: CarKind) -> Option<Transform> {
        let spec = kind.spec();
        match self {
            Entrance::Helicopter => {
                let car = self.car(t.min(DOWN), slot, spec.height);
                // Hangs back until the car stands, then it is off, over the traffic.
                let gone = (t - DOWN - 0.35).max(0.0);
                if t > OVER - 0.2 {
                    return None;
                }
                let away = v(gone * gone * 3.0, gone * gone * 4.2, -gone * gone * 5.5);
                let at = car.translation * v(1.0, 1.0, 1.0) + Vec3::Y * (spec.height + long(slot)) + away;
                let tilt = Quat::from_rotation_y(-(gone * 0.8).min(0.5)) * Quat::from_rotation_x(-(gone * 0.35).min(0.32)) * Quat::from_rotation_z((t * 1.9).sin() * 0.04);
                let body = Transform::from_translation(at).with_rotation(tilt);
                Some(match i {
                    0 => body,
                    1 => body * Transform::from_xyz(0.0, 1.62, 0.0).with_rotation(Quat::from_rotation_y(t * 19.0)),
                    2 => body * Transform::from_xyz(0.16, 0.86, 3.65).with_rotation(Quat::from_rotation_z(PI / 2.0) * Quat::from_rotation_y(t * 27.0)),
                    // Pulled up once they are off the hook.
                    _ => {
                        let up = 1.0 - part(gone, 0.0, 0.8);
                        if up <= 0.02 {
                            return None;
                        }
                        let top = body.translation;
                        let turn = car.rotation;
                        Transform::from_translation(top).with_rotation(turn).with_scale(v(up, up, up))
                    }
                })
            }
            Entrance::Bats => {
                let r = |k: i32| scatter(i as i32 + slot as i32 * 40, 500 + k);
                let gone = (t - 1.6).max(0.0) * (0.8 + 0.5 * r(1));
                let came = part(t, -0.2 + 0.7 * r(2), 0.5 + 0.7 * r(2));
                let left = 1.0 - part(gone, 1.1, 1.7);
                if came <= 0.01 || left <= 0.01 {
                    return None;
                }
                // Round and round where the car will be, and off in every direction.
                let a = r(3) * TAU + t * (3.4 + 1.7 * r(4)) * if i % 5 == 0 { -1.0 } else { 1.0 };
                let out = (0.75 + 0.75 * r(5)) + (1.0 - came) * 7.0 + gone * gone * 5.0;
                let (wide, high) = (spec.half_width + 0.2, spec.height * 0.5 + 0.35);
                let at = v(a.cos() * out * wide, (high + (r(6) * 2.0 - 1.0) * high * 0.95 + (1.0 - came) * 6.0 + gone * gone * (2.0 + 3.0 * r(7))).max(0.25), a.sin() * out * (spec.half_length * 0.62).max(1.3));
                let way = v(-a.sin(), 0.15 + gone * 0.4, a.cos()) * if i % 5 == 0 { -1.0 } else { 1.0 };
                let flap = (t * (17.0 + 5.0 * r(8)) + r(9) * TAU).sin();
                Some(Transform::from_translation(at).looking_to(way, Vec3::Y).with_scale(v(1.0 - 0.25 * flap.abs(), 0.18 + flap, 1.0) * (0.85 + 0.55 * r(10)) * left))
            }
            Entrance::Lift => {
                let open = part(t, 0.15, 0.7) * (1.0 - part(t, 4.0, 4.6));
                if open <= 0.01 {
                    return None;
                }
                let wide = Transform::from_scale(v(open, 1.0, open));
                Some(match i {
                    0 | 1 => wide,
                    2 => {
                        let car = self.car(t, slot, spec.height);
                        wide.with_translation(v(0.0, car.translation.y.min(0.0) + 0.034, 0.0))
                    }
                    _ => Transform::from_scale(Vec3::splat(open) * if (t * 2.2).fract() < 0.55 { v(1.0, 1.0, 1.0) } else { v(1.0, 0.45, 1.0) }),
                })
            }
        }
    }

    /// Dust, steam and whatever else is in the air, at so many seconds and for so many of them.
    pub fn air(self, puffs: &mut Puffs, place: Transform, t: f32, dt: f32, kind: CarKind, shop: bool) {
        let spec = kind.spec();
        let often = |puffs: &mut Puffs, rate: f32| (puffs.chance() * 0.5 + 0.5 < rate * dt, puffs.any_way(), puffs.chance());
        match self {
            Entrance::Helicopter if (1.0..DOWN + 0.5).contains(&t) => {
                let (now, way, turn) = often(puffs, 34.0);
                if now {
                    let a = turn * PI;
                    let out = place.rotation * v(a.cos(), 0.0, a.sin());
                    puffs.throw(Puff {
                        at: place.translation + out * (spec.half_width + 0.6) + Vec3::Y * 0.2,
                        speed: out * (5.0 + way.x * 2.0) + Vec3::Y * 0.5,
                        drag: 1.6,
                        span: 0.9,
                        size: (0.25, 0.75),
                        color: 0xE6CDB4,
                        solid: 0.6,
                        turn: a,
                        shop,
                        ..default()
                    });
                }
            }
            Entrance::Bats if t < 2.0 => {
                let (now, way, turn) = often(puffs, if t > 1.4 { 130.0 } else { 26.0 });
                if now {
                    puffs.throw(Puff {
                        at: place * (way * v(spec.half_width, spec.height * 0.4, spec.half_length * 0.8) + Vec3::Y * spec.height * 0.45),
                        speed: way * if t > 1.4 { 3.2 } else { 0.7 } + Vec3::Y * 0.4,
                        drag: 1.5,
                        span: 0.95,
                        size: (0.5, 1.25),
                        color: 0x5A4591,
                        solid: 0.88,
                        turn: turn * PI,
                        shop,
                        ..default()
                    });
                }
            }
            Entrance::Lift if (0.4..DOWN + 0.5).contains(&t) => {
                let (now, way, turn) = often(puffs, 46.0);
                if now {
                    let side = if turn > 0.0 { 1.0 } else { -1.0 };
                    let at = v(side * (spec.half_width + 0.4), 0.1, way.z * spec.half_length);
                    puffs.throw(Puff {
                        at: place * at,
                        speed: place.rotation * v(side * 1.5, 2.6 + way.y, way.z * 0.4),
                        drag: 1.4,
                        span: 0.8,
                        size: (0.14, 0.62),
                        color: 0xFFF4E6,
                        solid: 0.72,
                        turn: turn * PI,
                        shop,
                        ..default()
                    });
                }
                if t > DOWN - 0.1 && often(puffs, 60.0).0 {
                    puffs.throw(Puff {
                        kind: Kind::Glint,
                        at: place * (way * v(spec.half_width + 0.7, spec.height, spec.half_length + 0.6) + Vec3::Y * spec.height * 0.6),
                        span: 0.45,
                        size: (0.0, 0.42),
                        color: 0xFFD658,
                        solid: 1.0,
                        shop,
                        ..default()
                    });
                }
            }
            _ => {}
        }
    }

    /// What is heard between two moments.
    fn heard(self, from: f32, to: f32) -> Vec<crate::audio::shots::Shot> {
        let at = |when: f32| (from..to).contains(&when);
        let every = |gap: f32, until: f32| from < until && (from / gap).floor() != (to / gap).floor();
        let mut all = vec![];
        match self {
            Entrance::Helicopter => {
                if every(0.105, 4.4) {
                    // Nearer and nearer, and then away.
                    all.push(sounds::chop().placed(0.0, (0.35 + 0.35 * to).min(1.0) * (1.0 - part(to, 3.0, 4.4) * 0.9)));
                }
                if at(DOWN) {
                    all.push(sounds::thud());
                }
            }
            Entrance::Bats => {
                if every(0.36, 2.9) {
                    all.push(sounds::flutter().placed(0.0, 1.0 - part(to, 1.8, 2.9) * 0.8));
                }
                if at(1.6) {
                    all.extend([sounds::swish(), sounds::thud()]);
                }
            }
            Entrance::Lift => {
                if at(0.75) {
                    all.push(sounds::hydraulics());
                }
                if at(DOWN) {
                    all.push(sounds::tada());
                }
            }
        }
        all
    }
}

/// How far a helicopter is above its car, so that four of them have room.
fn long(slot: usize) -> f32 {
    [3.4, 6.2, 8.8, 5.0][slot % 4]
}

fn helicopter(color: Rgb) -> Shape {
    let mut m = Shape::new();
    m.surface(Surface::Paint);
    m.blob(v(0.0, 0.62, -0.2), v(0.95, 0.88, 1.55), 0.0, 0, PAINT);
    m.rod(v(0.0, 0.82, 0.9), v(0.0, 0.98, 3.6), 0.17, 9, PAINT);
    m.lit();
    m.blob(v(0.0, 0.42, -0.2), v(0.965, 0.42, 1.57), 0.0, 0, color);
    m.surface(Surface::Glass).blob(v(0.0, 0.86, -0.86), v(0.80, 0.62, 0.95), 0.0, 0, GLASS).lit();
    m.cube(v(0.0, 1.30, 3.62), v(0.09, 1.0, 0.55), color);
    m.cube(v(0.0, 0.95, 3.1), v(1.3, 0.07, 0.34), color);
    m.cube(v(0.0, 1.46, 0.0), v(0.5, 0.26, 0.9), DARK);
    m.rod(v(0.0, 1.4, 0.0), v(0.0, 1.70, 0.0), 0.07, 6, DARK);
    for side in [-1.0, 1.0] {
        let x = side * 0.85;
        m.rod(v(x, -0.42, -1.4), v(x, -0.42, 1.1), 0.06, 6, DARK);
        for z in [-0.75, 0.5] {
            m.rod(v(x, -0.42, z), v(side * 0.55, 0.05, z), 0.045, 6, DARK);
        }
    }
    m.glowing().blob(v(0.0, -0.16, -1.05), v(0.11, 0.09, 0.11), 0.0, 0, 0xFFF3CF);
    m
}

fn rotor(r: f32) -> Shape {
    let mut m = Shape::new();
    for i in 0..4 {
        let mut blade = Shape::new();
        blade.cube(v(0.0, 0.0, -r * 0.54), v(r * 0.085, 0.03, r * 0.92), DARK);
        blade.cube(v(0.0, 0.0, -r * 0.94), v(r * 0.087, 0.034, r * 0.12), ACCENT);
        m.add(&blade, Transform::from_rotation(Quat::from_rotation_y(i as f32 / 4.0 * TAU)));
    }
    m.column(Vec3::Y * -0.05, 0.1, (r * 0.07, r * 0.07), 8, DARK);
    m
}

/// Down to the four corners of the roof, from the hook.
fn ropes(kind: CarKind, long: f32) -> Shape {
    let spec = kind.spec();
    let mut m = Shape::new();
    m.blob(v(0.0, -0.75, 0.0), Vec3::splat(0.13), 0.0, 0, ACCENT);
    m.rod(v(0.0, -0.1, 0.0), v(0.0, -0.75, 0.0), 0.035, 5, DARK);
    for x in [-1.0, 1.0] {
        for z in [-1.0, 1.0] {
            let corner = v(x * spec.half_width * 0.92, -long - spec.height * 0.42, z * spec.half_length * 0.72);
            m.rod(v(0.0, -0.75, 0.0), corner, 0.035, 5, DARK);
        }
    }
    m
}

fn bat() -> Shape {
    const FUR: Rgb = 0x3A2C63;
    const WING: Rgb = 0x54418A;
    let mut m = Shape::new();
    m.blob(v(0.0, 0.0, 0.0), v(0.10, 0.09, 0.16), 0.0, 0, FUR);
    m.blob(v(0.0, 0.05, -0.16), v(0.09, 0.085, 0.085), 0.0, 0, FUR);
    for side in [-1.0, 1.0] {
        m.rod(v(side * 0.045, 0.10, -0.16), v(side * 0.075, 0.20, -0.15), 0.022, 4, FUR);
        // Up and out, with three points at the back. Both sides of it.
        let p = |x: f32, y: f32, z: f32| v(side * x, y, z);
        let (root, wrist, tip) = (p(0.06, 0.02, -0.06), p(0.34, 0.20, -0.16), p(0.66, 0.10, 0.02));
        let back = [p(0.50, 0.12, 0.10), p(0.42, 0.11, 0.24), p(0.30, 0.08, 0.12), p(0.20, 0.05, 0.25), p(0.05, 0.0, 0.12)];
        let mut edge = vec![tip];
        edge.extend(back);
        edge.push(root);
        for two in edge.windows(2) {
            m.tri(wrist, two[0], two[1], WING);
            m.tri(wrist, two[1], two[0], WING);
        }
    }
    m.glowing();
    for side in [-1.0, 1.0] {
        m.blob(v(side * 0.038, 0.065, -0.235), v(0.022, 0.026, 0.016), 0.0, 0, 0xFFD23F);
    }
    m
}

/// A frame in stripes around the hatch.
fn hazard(w: f32, l: f32) -> Shape {
    let mut m = Shape::new();
    let thick = 0.24;
    let mut side = |from: Vec3, to: Vec3, out: Vec3| {
        let count = ((to - from).length() / 0.36).round().max(1.0) as usize;
        for i in 0..count {
            let p = |k: f32| from.lerp(to, k / count as f32) + Vec3::Y * 0.040;
            let color = if i % 2 == 0 { ACCENT } else { DARK };
            let (a, b) = (p(i as f32), p(i as f32 + 1.0));
            m.quad(a, a + out * thick, b + out * thick, b, color);
        }
    };
    side(v(w, 0.0, l), v(w, 0.0, -l), Vec3::X);
    side(v(-w, 0.0, -l), v(-w, 0.0, l), Vec3::NEG_X);
    side(v(w + thick, 0.0, -l), v(-w - thick, 0.0, -l), Vec3::NEG_Z);
    side(v(-w - thick, 0.0, l), v(w + thick, 0.0, l), Vec3::Z);
    m
}

fn lamps(w: f32, l: f32) -> Shape {
    let mut m = Shape::new();
    for x in [-1.0, 1.0] {
        for z in [-1.0, 1.0] {
            let at = v(x * (w + 0.12), 0.04, z * (l + 0.12));
            m.lit().column(at, 0.10, (0.13, 0.11), 8, DARK);
            m.glowing().column(at + Vec3::Y * 0.10, 0.20, (0.09, 0.05), 8, 0xFFC23A);
        }
    }
    m
}

/// The pieces of one entrance in the world, or in the shop.
pub struct Set {
    what: (Entrance, CarKind, usize, Rgb),
    pieces: Vec<Entity>,
}

impl Set {
    pub fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, what: (Entrance, CarKind, usize, Rgb), layer: usize) -> Self {
        let (entrance, kind, slot, color) = what;
        let shapes = entrance.pieces(kind, slot, color);
        // A cloud of bats is one bat many times.
        let one = (entrance == Entrance::Bats).then(|| meshes.add(shapes[0].build()));
        let pieces = shapes.iter().map(|shape| {
            let mesh = one.clone().unwrap_or_else(|| meshes.add(shape.build()));
            let mut it = commands.spawn((Mesh3d(mesh), MeshMaterial3d(ink.clone()), Transform::default(), Visibility::Hidden, RenderLayers::layer(layer)));
            if entrance == Entrance::Lift {
                it.insert(NotShadowCaster);
            }
            it.id()
        });
        Self { what, pieces: pieces.collect() }
    }

    pub fn show<F: bevy::ecs::query::QueryFilter>(&self, places: &mut Query<(&mut Transform, &mut Visibility), F>, base: Transform, t: f32) {
        let (entrance, kind, slot, _) = self.what;
        for (i, piece) in self.pieces.iter().enumerate() {
            let Ok((mut place, mut visible)) = places.get_mut(*piece) else { continue };
            match entrance.piece(i, t, slot, kind).filter(|_| t < OVER) {
                Some(at) => {
                    *place = base * at;
                    visible.set_if_neq(Visibility::Inherited);
                }
                None => _ = visible.set_if_neq(Visibility::Hidden),
            }
        }
    }

    pub fn strike(self, commands: &mut Commands) {
        for piece in self.pieces {
            commands.entity(piece).despawn();
        }
    }
}

/// Puts everybody who has one where they are on their way to the grid.
pub fn arrive(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (game, settings, session, look): (Res<Game>, Res<Settings>, Res<Session>, Res<Look>),
    (any, screen, lows): (Res<Arrivals>, Res<State<Screen>>, Res<Lows>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut puffs: ResMut<Puffs>,
    mut play: MessageWriter<Play>,
    mut own: Single<&mut Transform, With<PlayerCar>>,
    mut cars: Query<(&view::Car, &mut Transform), Without<PlayerCar>>,
    mut places: Query<(&mut Transform, &mut Visibility), (Without<PlayerCar>, Without<view::Car>, Without<Eye>)>,
    mut sets: Local<Vec<Set>>,
    mut last: Local<f32>,
) {
    let Some(left) = game.intro().filter(|_| any.0) else {
        for set in sets.drain(..) {
            set.strike(&mut commands);
        }
        *last = 0.0;
        return;
    };
    let now = sim::INTRO - left;
    let from = std::mem::replace(&mut *last, now);
    let dt = if game.paused { 0.0 } else { time.delta_secs().min(0.05) };
    let mut all: Vec<((Entrance, CarKind, usize, Rgb), Transform)> = vec![];
    // They come one after another, not much apart.
    let late = |slot: usize| slot as f32 * 0.16;
    let w = &game.world;
    if let Some(entrance) = settings.worn(w.own_kind()).wear.entrance() {
        let slot = w.me as usize;
        all.push(((*entrance, w.car.kind, slot, look.ball), **own * down(-lows.of(w, w.ride))));
        **own = **own * entrance.car(now - late(slot), slot, w.car.kind.spec().height);
    }
    for (car, mut place) in &mut cars {
        let Some(r) = session.remotes.get(car.0).filter(|_| session.status == Status::Playing) else { continue };
        let Some(player) = session.room.iter().flat_map(|r| &r.players).find(|p| p.id == r.id) else { continue };
        let Some(entrance) = player.wear.entrance() else { continue };
        let slot = r.slot as usize;
        let color = view::COLORS[(player.color as usize).min(view::COLORS.len() - 1)];
        all.push(((*entrance, r.kind, slot, color), *place * down(-lows.of(w, r.ride))));
        *place = *place * entrance.car(now - late(slot), slot, r.kind.spec().height);
    }
    for old in sets.extract_if(.., |s| all.iter().all(|a| a.0 != s.what)) {
        old.strike(&mut commands);
    }
    let much = 0.4 + 0.6 * settings.effects.strength();
    for (i, (what, place)) in all.iter().enumerate() {
        let t = now - late(what.2);
        match sets.iter().find(|s| s.what == *what) {
            Some(set) => set.show(&mut places, *place, t),
            None => sets.push(Set::build(&mut commands, &mut meshes, &look.ink, *what, 0)),
        }
        what.0.air(&mut puffs, *place, t, dt * much, what.1, false);
        // Four at once are not four times as loud, and two of a kind are heard once.
        let first = all[..i].iter().all(|a| a.0.0 != what.0);
        if first && now > from && *screen.get() == Screen::Playing {
            for shot in what.0.heard(from - late(what.2), t) {
                play.write(Play(shot.placed(0.0, if i == 0 { 0.9 } else { 0.5 })));
            }
        }
    }
}
