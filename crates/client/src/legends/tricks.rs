//! What makes two of the legendary cars odd: the Shot Caller hops on its hydraulics, and
//! the Albatross brakes with a parachute. Both are only for show. The Bogetta's picnic is
//! tied on like everything else in `cargo`, and comes off the same way.

use bevy::{light::NotShadowCaster, prelude::*};
use sim::{CarKind, Kind};
use std::f32::consts::{PI, TAU};

use crate::{
    Game,
    art::{Ink, Rgb, Shape, Surface},
    audio::{Play, shots},
    bass::{Bass, Rig},
    clips::Cast,
    emotes::{Emotes, cars::Trick},
    garage,
    input::Controls,
    scene::{self, Look, PAINT, PlayerCar, TrafficBody},
    shade::Glow,
    signals::Signals,
};

// -------------------------------------------------------------------- Hopping

pub fn hops(kind: CarKind) -> bool {
    kind == CarKind::ShotCaller
}

/// Seconds for each hop, and for all four of them.
const BEAT: f32 = 0.52;
pub const ROUND: f32 = BEAT * 4.0;

/// How far the body is off its wheels at a moment: nose, tail, nose, and all four at once.
pub fn hop(t: f32, hard: f32) -> Transform {
    let beat = (t / BEAT).floor();
    let up = ((t / BEAT).fract() * PI).sin() * hard;
    let (lift, pitch) = match beat.rem_euclid(4.0) as i32 {
        0 | 2 => (0.09, 0.055),
        1 => (0.07, -0.040),
        _ => (0.20, 0.0),
    };
    Transform::from_xyz(0.0, lift * up, 0.0).with_rotation(Quat::from_rotation_x(pitch * up))
}

/// The player's own: hops while they lean on the horn, and by itself at the start.
#[derive(Resource, Default)]
pub struct Hop {
    hard: f32,
    pub now: Transform,
}

pub fn own(game: Res<Game>, signals: Res<Signals>, time: Res<Time<Real>>, bass: Res<Bass>, (glows, me): (Query<(&Glow, &ChildOf)>, Query<(), With<PlayerCar>>), emotes: Res<Emotes>, mut play: MessageWriter<Play>, mut hop: ResMut<Hop>) {
    let w = &game.world;
    if let Some(t) = emotes.me.filter(|m| w.foot.is_none() && m.trick() == Some(Trick::Surf)).map(|m| m.time()) {
        hop.now = crate::emotes::cars::swell(t);
        return;
    }
    if !hops(w.car.kind) {
        // Whatever has speakers in it trembles with them.
        let loud = glows.iter().any(|(glow, on)| glow.bass().is_some_and(Rig::plays) && me.contains(on.parent()));
        *hop = Hop { hard: 0.0, now: if loud { bass.shake(time.elapsed_secs()) } else { bass.shakes_near(time.elapsed_secs()) } };
        return;
    }
    // Shown off on purpose, it begins with the first one, and with the pumps.
    if let Some(t) = emotes.me.filter(|m| w.foot.is_none() && m.trick() == Some(Trick::Hop)).map(|m| m.time()) {
        let dt = time.delta_secs().min(0.1);
        if (t / BEAT).floor() != ((t - dt) / BEAT).floor() {
            play.write(Play(shots::pump()));
        }
        hop.hard = 1.0;
        hop.now = bass.shake(time.elapsed_secs()) * self::hop(t, 1.0);
        return;
    }
    let slow = w.car.speed.abs() < 1.0 && w.crashed <= 0.0 && !w.disabled();
    let want = if signals.horn { 1.0 } else if slow && w.clock <= 0.0 { 0.6 } else { 0.0 };
    hop.hard += (want - hop.hard) * (time.delta_secs().min(0.05) * 5.0).min(1.0);
    hop.now = bass.shake(time.elapsed_secs()) * self::hop(time.elapsed_secs(), if hop.hard < 0.02 { 0.0 } else { hop.hard });
}

/// The same for the one in traffic, which is drawn in two parts while its driver is in it.
pub struct Hopper {
    pub body: Entity,
    whole: Handle<Mesh>,
    wheels: Handle<Mesh>,
}

impl Hopper {
    pub fn new(
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        ink: &Handle<Ink>,
        car: CarKind,
        whole: Handle<Mesh>,
        parent: Entity,
    ) -> Self {
        let (mut low, high) = (Shape::new(), garage::loaded(car, garage::paint(car)));
        for (place, wheel) in garage::turning(car) {
            low.add(&wheel, Transform::from_translation(place));
        }
        let body = commands
            .spawn((Mesh3d(meshes.add(high.build())), MeshMaterial3d(ink.clone()), Transform::default(), ChildOf(parent)))
            .id();
        Self { body, whole, wheels: meshes.add(low.build()) }
    }

    /// `alive` is false once somebody else has it, and then it is a car like any other. Its
    /// insides stay in place without their outside, which the whole shape brings along.
    pub fn hop(
        &self,
        mesh: &mut Mut<Mesh3d>,
        shown: &mut Query<(&mut Visibility, &mut Transform), Without<super::drivers::Star>>,
        alive: bool,
        now: Transform,
    ) {
        let split = mesh.0 == self.wheels;
        if alive != split {
            mesh.0 = if alive { self.wheels.clone() } else { self.whole.clone() };
        }
        if let Ok((_, mut t)) = shown.get_mut(self.body) {
            // Hidden inside the whole one, which is a little larger.
            *t = if alive { now } else { Transform::from_scale(Vec3::splat(0.995)) };
        }
    }
}

// ------------------------------------------------------------------ Parachute

/// Of the player's car, or of the one in traffic.
#[derive(Component)]
pub struct Chute(bool, f32);

pub fn chute() -> Shape {
    const PANELS: usize = 14;
    const COLORS: [Rgb; 2] = [0x2450C8, PAINT];
    let mut m = Shape::new();
    // Opens towards -z, where the car is.
    let ring = |r: f32, z: f32, turn: bool| -> Vec<Vec3> {
        (0..=PANELS)
            .map(|i| {
                let a = i as f32 / PANELS as f32 * TAU * if turn { -1.0 } else { 1.0 };
                Vec3::new(a.cos() * r, a.sin() * r, z)
            })
            .collect()
    };
    let bowl = [(0.72, 0.0), (0.74, 0.16), (0.62, 0.36), (0.36, 0.50), (0.10, 0.55)];
    for inside in [false, true] {
        let rows: Vec<Vec<Vec3>> = bowl.iter().map(|&(r, z)| ring(r - if inside { 0.01 } else { 0.0 }, z, inside)).collect();
        m.surface(Surface::Lit).skin(&rows, |_, j| Some(COLORS[j % 2]));
    }
    for i in 0..PANELS / 2 {
        let a = i as f32 / (PANELS / 2) as f32 * TAU;
        m.rod(Vec3::new(0.0, 0.0, -2.0), Vec3::new(a.cos() * 0.72, a.sin() * 0.72, 0.0), 0.008, 3, PAINT);
    }
    m
}

pub fn pack(mut commands: Commands, look: Res<Look>, mut meshes: ResMut<Assets<Mesh>>) {
    let mesh = meshes.add(chute().build());
    for mine in [true, false] {
        commands.spawn((
            Chute(mine, 0.0),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(look.ink.clone()),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

/// Where it is behind the car, open this far.
pub fn billow(open: f32, time: f32) -> Transform {
    let sway = Quat::from_rotation_x((time * 9.0).sin() * 0.05) * Quat::from_rotation_y((time * 7.0).cos() * 0.06);
    let size = Vec3::new(0.25 + 0.75 * open, 0.25 + 0.75 * open, 1.0) * open.max(0.05).sqrt();
    Transform::from_xyz(0.0, 0.46, 4.55)
        * Transform::from_rotation(sway)
        * Transform::from_xyz(0.0, 0.30 * open, 2.0 * size.z).with_scale(size)
}

/// Opens it for hard braking at speed, and lets it go again.
pub fn brake(
    game: Res<Game>,
    controls: Res<Controls>,
    time: Res<Time<Real>>,
    own: Query<(&Transform, &Visibility), (With<PlayerCar>, Without<Chute>)>,
    traffic: Query<(&TrafficBody, &Transform), Without<Chute>>,
    mut chutes: Query<(&mut Chute, &mut Transform, &mut Visibility)>,
) {
    let w = &game.world;
    let dt = if game.paused { 0.0 } else { time.delta_secs().min(0.05) };
    let star = w.traffic.vehicles.iter().position(|v| v.kind == Kind::Legend(CarKind::Albatross));
    for (mut chute, mut t, mut visible) in &mut chutes {
        let car = if chute.0 {
            let it = own.single().ok().filter(|_| w.car.kind == CarKind::Albatross && w.foot.is_none());
            // Once open it stays until the car is slow, or on the gas again.
            let input = if game.bot { game.thought } else { controls.drive };
            let open = input.brake > 0.6 && w.car.speed > if chute.1 > 0.0 { 9.0 } else { 30.0 };
            it.filter(|(_, v)| **v != Visibility::Hidden).map(|(t, _)| (*t, open))
        } else {
            star.and_then(|i| {
                let l = w.loose_at(i).filter(|l| l.wrecked.is_none())?;
                let open = l.accel < -3.5 && l.body.vs > if chute.1 > 0.0 { 6.0 } else { 20.0 };
                traffic.iter().find(|(b, _)| b.0 == i).map(|(_, t)| (*t, open))
            })
        };
        let Some((car, open)) = car else {
            chute.1 = 0.0;
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        chute.1 = (chute.1 + if open { dt * 5.0 } else { -dt * 3.0 }).clamp(0.0, 1.0);
        visible.set_if_neq(if chute.1 > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
        *t = car * billow(chute.1, w.time);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Hop>()
        .add_systems(PostStartup, pack)
        .add_systems(Update, own.after(crate::signals::read).after(crate::emotes::cars::watch).before(scene::Draw).in_set(Cast))
        .add_systems(Update, brake.after(scene::Draw).in_set(Cast));
}
