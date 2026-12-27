//! The fire out of the exhausts of whoever boosts: our own car, and those of the others.

use bevy::{light::NotShadowCaster, prelude::*};
use sim::{CarKind, Twist};

use crate::{
    Game,
    art::{Rgb, Shape, scatter},
    clips::Cast,
    emotes::cars::{self, Shows, Trick},
    garage,
    net::Session,
    scene::Draw,
    settings::Settings,
};

/// Its length next to the model. With a boost that never runs out it is a sight of its own.
const USUAL: f32 = 0.8;
const ENDLESS: f32 = 1.5;
/// It shoots out this much longer at first, and takes about this many seconds to settle.
const BURST: (f32, f32) = (0.8, 0.12);
/// Seconds until it is gone.
const DIES: f32 = 0.09;

pub fn plugin(app: &mut App) {
    app.init_resource::<Fire>().add_systems(Update, burn.after(Draw).in_set(Cast));
}

/// The fire, and what a car without an exhaust shows instead: see `chip_shot::glow`.
#[derive(Resource)]
pub struct Fire(Handle<Mesh>, Handle<Mesh>);

/// One exhaust.
#[derive(Component)]
pub struct Flame {
    /// Nobody for our own car, or an index into `Session::remotes`.
    whose: Option<usize>,
    /// Left (-1) or right (1).
    side: f32,
    /// Seconds that it has burned, and how much of it is there.
    burned: f32,
    lit: f32,
}

impl FromWorld for Fire {
    fn from_world(world: &mut World) -> Self {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        Self(meshes.add(jet().build()), meshes.add(crate::legends::chip_shot::glow().build()))
    }
}

/// Both of a vehicle, made of what it is made of.
pub fn pair<M: Material>(whose: Option<usize>, fire: &Fire, skin: &Handle<M>) -> [impl Bundle + use<M>; 2] {
    [-1.0, 1.0].map(|side| {
        let flame = Flame { whose, side, burned: 0.0, lit: 0.0 };
        (flame, Mesh3d(fire.0.clone()), MeshMaterial3d(skin.clone()), Transform::from_scale(Vec3::ZERO), NotShadowCaster)
    })
}

/// Tongues of fire, one in the middle and the others around it.
fn jet() -> Shape {
    const FIRE: [Rgb; 5] = [0xFFF3CF, 0xFFE27A, 0xF5B82E, 0xF47A2A, 0xFF1F8F];
    let mut tongues = Shape::new();
    tongues.glowing().lathe(Vec3::ZERO, &[(0.08, 0.0), (0.17, 0.2), (0.18, 0.42), (0.14, 0.72), (0.08, 1.02), (0.0, 1.45)], 8, |i| FIRE[i]);
    for i in 0..7 {
        // Each leans out its own way.
        let (a, long) = (i as f32 * 2.4, 0.55 + 0.5 * scatter(i, 77));
        let mut one = Shape::new();
        one.glowing().lathe(Vec3::ZERO, &[(0.02, 0.0), (0.075, 0.3 * long), (0.0, long)], 5, |_| FIRE[2 + i as usize % 3]);
        let lean = Quat::from_axis_angle(Vec3::new(a.cos(), 0.0, a.sin()), 0.2);
        tongues.add(&one, Transform::from_xyz(-a.sin() * 0.1, 0.18 + 0.09 * i as f32, a.cos() * 0.1).with_rotation(lean));
    }
    let mut jet = Shape::new();
    jet.add(&tongues, Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
    jet
}

/// Whether there is only one exhaust, on the right.
fn has_one(kind: CarKind) -> bool {
    kind.is_bike() || matches!(kind, CarKind::Dogleg | CarKind::Pickup | CarKind::Bus)
}

fn burn(
    (game, session, settings, time, shows, fire): (Res<Game>, Res<Session>, Res<Settings>, Res<Time>, Res<Shows>, Res<Fire>),
    mut flames: Query<(&mut Flame, &mut Transform, &mut Mesh3d, &ChildOf)>,
) {
    let (w, dt) = (&game.world, time.delta_secs());
    let usual = if w.twist == Some(Twist::FullTank) { ENDLESS } else { USUAL };
    let calm = settings.effects.strength();
    for (mut flame, mut t, mut mesh, on) in &mut flames {
        let (kind, boosting) = match flame.whose {
            None => (w.car.kind, w.car.boosting),
            Some(i) => session.remotes.get(i).map_or((CarKind::Coupe, false), |r| (r.kind, r.boosting)),
        };
        let boosting = boosting || shows.of(on.parent(), Trick::Flames).is_some_and(cars::spits);
        if !boosting && flame.lit == 0.0 || has_one(kind) && flame.side < 0.0 {
            t.set_if_neq(Transform::from_scale(Vec3::ZERO));
            continue;
        }
        if boosting {
            flame.burned = if flame.lit == 0.0 { 0.0 } else { flame.burned + dt };
            flame.lit = 1.0;
        } else {
            flame.lit = (flame.lit - dt / DIES).max(0.0);
        }
        // No fire where nothing burns: the dark between its fins lights up, from the cabin to the tail, and stays as
        // bright as it is. A hand over a lamp, not a flame.
        if kind == CarKind::ChipShot {
            if mesh.0 != fire.1 {
                mesh.0 = fire.1.clone();
            }
            let long = (flame.burned / BURST.1).min(1.0) * flame.lit;
            *t = Transform::from_translation(garage::fit(kind).exhaust).with_scale(Vec3::new(flame.side, 1.0, long.max(0.001)));
            continue;
        }
        if mesh.0 != fire.0 {
            mesh.0 = fire.0.clone();
        }
        // The two of a car don't flicker as one, nor do two cars.
        let phase = w.time * 47.0 + flame.side * 1.3 + flame.whose.map_or(0.0, |i| i as f32 + 1.0) * 2.1;
        let flicker = 0.14 * calm * (phase.sin() + 0.5 * (phase * 2.3).sin());
        let long = usual * (1.0 + BURST.0 * (-flame.burned / BURST.1).exp() + flicker) * flame.lit;
        let wide = (1.0 - 0.5 * flicker) * flame.lit;
        let size = if kind.is_bike() { Vec3::new(0.5, 0.5, 0.6) } else { Vec3::ONE };
        *t = Transform::from_translation(garage::fit(kind).exhaust * Vec3::new(flame.side, 1.0, 1.0))
            .with_scale(size * Vec3::new(wide, wide, long));
    }
}
