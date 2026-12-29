//! The dance floor that the best dances bring along: under the car at the finish, and on
//! the stage of the shop.

use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, prelude::*};

use protocol::Emote;

use super::Groove;
use crate::{
    Game,
    art::{Ink, Rgb, Shape},
    clips::Cast,
    menu::Menu,
    people::{Slot, stage},
    preview,
    scene::{Draw, Look, PlayerCar},
    settings::{Screen, Settings},
    tuning::Lows,
};

const COLORS: [Rgb; 5] = [0xF5B82E, 0x2FBFB0, 0xC3A6D8, 0xFBEBCF, 0xF08A4B];
const DARK: Rgb = 0x2B2347;
/// Over the light and the shadow under a car.
pub const HIGH: f32 = 0.042;
/// Pictures that take turns, one for every beat.
const TURNS: usize = 4;

pub fn plugin(app: &mut App) {
    app.init_resource::<Dancers>().add_systems(Startup, setup).add_systems(Update, light.after(Draw).after(crate::foot::Figures).in_set(Cast));
}

/// Where somebody on foot dances who brings their own floor. `foot` writes them down.
#[derive(Resource, Default)]
pub struct Dancers(pub Vec<Transform>);

/// As many of them as there can be players.
const FEET: usize = protocol::MAX_PLAYERS;

#[derive(Component)]
struct Lights {
    turns: [Handle<Mesh>; TURNS],
    shop: bool,
    /// For one of the `Dancers`.
    feet: Option<usize>,
    /// How far it has unfolded.
    open: f32,
}

fn color(x: i32, z: i32, turn: usize) -> Rgb {
    let on = (x + z + turn as i32).rem_euclid(2) == 0;
    if on { COLORS[(x * 3 + z * 7 + turn as i32 * 2).rem_euclid(5) as usize] } else { DARK }
}

pub fn under_the_car(turn: usize) -> Shape {
    let mut m = Shape::new();
    m.glowing();
    let size = 1.12;
    for x in -3..=3_i32 {
        for z in -4..=4_i32 {
            // No sharp corners.
            if x.abs() == 3 && z.abs() == 4 {
                continue;
            }
            let (x0, z0) = ((x as f32 - 0.46) * size, (z as f32 - 0.46) * size);
            m.floor((x0, x0 + size * 0.92), (z0, z0 + size * 0.92), 0.0, color(x, z, turn));
        }
    }
    m
}

fn on_stage(turn: usize) -> Mesh {
    let mut m = Shape::new();
    m.glowing();
    const SLICES: i32 = 12;
    for ring in 0..3 {
        let (r0, r1) = (ring as f32 * 0.265 + 0.01, (ring + 1) as f32 * 0.265 - 0.01);
        for i in 0..SLICES {
            let p = |r: f32, side: f32| {
                let a = (i as f32 + 0.5 + side * 0.46) / SLICES as f32 * std::f32::consts::TAU;
                Vec3::new(a.cos() * r, 0.0, -a.sin() * r)
            };
            m.quad(p(r0, -1.0), p(r1, -1.0), p(r1, 1.0), p(r0, 1.0), color(i, ring, turn));
        }
    }
    m.build()
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut inks: ResMut<Assets<Ink>>) {
    let feet = (0..FEET).map(|i| (false, Some(i)));
    for (shop, feet) in [(false, None), (true, None)].into_iter().chain(feet) {
        let turns: [_; TURNS] = std::array::from_fn(|i| meshes.add(if shop || feet.is_some() { on_stage(i) } else { under_the_car(i).build() }));
        let mut it = commands.spawn((
            Mesh3d(turns[0].clone()),
            Lights { turns, shop, feet, open: 0.0 },
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
            RenderLayers::layer(if shop { preview::LAYER } else { 0 }),
        ));
        if shop {
            it.insert(MeshMaterial3d(inks.add(Ink::default())));
        }
    }
}

fn light(
    mut commands: Commands,
    (time, groove, screen): (Res<Time<Real>>, Res<Groove>, Res<State<Screen>>),
    (game, settings, menu): (Res<Game>, Res<Settings>, Res<Menu>),
    (look, dancers, lows): (Res<Look>, Res<Dancers>, Res<Lows>),
    car: Single<&Transform, (With<PlayerCar>, Without<Lights>)>,
    mut lights: Query<(Entity, &mut Lights, &mut Transform, &mut Mesh3d, &mut Visibility, Has<MeshMaterial3d<Ink>>)>,
) {
    let brings = |who: &crate::people::Character| who.part(Slot::Celebration).floor;
    for (entity, mut it, mut at, mut mesh, mut shown, ready) in &mut lights {
        if !ready {
            commands.entity(entity).insert(MeshMaterial3d(look.ink.clone()));
        }
        let on = if it.shop {
            let emote = menu.emote(&settings).map(|e| matches!(e, Emote::Dance(i) if Slot::Celebration.parts()[usize::from(i)].floor));
            let on = emote.unwrap_or_else(|| menu.celebrating() && brings(&menu.dressed(&settings).driver));
            (menu.shops(*screen.get()) || *screen.get() == Screen::Driver) && on
        } else if let Some(i) = it.feet {
            i < dancers.0.len()
        } else {
            let dances = game.ending().is_some_and(|f| f.applause().is_some());
            dances && *screen.get() == Screen::Playing && brings(&settings.worn(game.world.own_kind()).driver)
        };
        let step = time.delta_secs().min(0.05) * 2.6;
        it.open = if on { (it.open + step).min(1.0) } else { 0.0 };
        shown.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        if !on {
            continue;
        }
        let place = if let Some(i) = it.feet {
            // Larger than on the stage, where the camera is close.
            dancers.0[i] * Transform::from_xyz(0.0, HIGH, 0.0).with_scale(Vec3::splat(1.35))
        } else if it.shop { Transform::from_translation(stage::PLACE + Vec3::Y * 0.006) } else { **car * Transform::from_xyz(0.0, HIGH + lows.of(&game.world, game.world.ride), 0.0) };
        let grown = 1.0 - (1.0 - it.open).powi(3);
        *at = place.with_scale(place.scale * Vec3::new(grown, 1.0, grown).max(Vec3::splat(0.01)));
        let turn = groove.beat.max(0.0) as usize % TURNS;
        if mesh.0 != it.turns[turn] {
            mesh.0 = it.turns[turn].clone();
        }
    }
}
