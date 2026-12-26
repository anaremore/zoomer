//! The lamps on the roof of a police car while its siren is on. The lens has a bright middle, light hangs around it in
//! flat rings, and a pool of it falls on the street and on whatever is near. Red and blue take turns, see `scene::flashes`.

use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{
    Game,
    art::{Rgb, Shape},
    epic::balls,
    scene::{self, Draw, Eye, PlayerCar},
    net::view,
    settings::{Settings, View},
};

/// Of the left lens and the right one: the color, and its middle.
const COLORS: [(Rgb, Rgb); 2] = [(0xFF3B46, 0xFFC4B4), (0x4C8DFF, 0xCFE4FF)];
/// The rings around a lens: how far out each goes, and how strong it is.
const RINGS: [(f32, f32); 3] = [(0.28, 0.34), (0.42, 0.13), (0.58, 0.025)];
/// From here on the rings keep their size in the picture, up to so many times as large.
const FAR: (f32, f32) = (24.0, 3.5);
/// How strong the pool is, and how far it reaches.
const POOL: (f32, f32) = (0.70, 8.0);

/// On the lens itself, which is scaled away while it is off. The number is its side, as in `scene::flashes`.
#[derive(Component)]
pub struct Lens(pub f32);

#[derive(Component)]
struct Rings;

#[derive(Component)]
struct Pool;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (put, shine).chain().after(Draw).after(view::Remotes));
}

fn colors(side: f32) -> (Rgb, Rgb) {
    COLORS[usize::from(side > 0.0)]
}

pub fn lens(side: f32) -> Shape {
    let (color, middle) = colors(side);
    let mut m = Shape::new();
    m.glowing().cube(Vec3::ZERO, Vec3::new(0.60, 0.20, 0.30), color).cube(Vec3::ZERO, Vec3::new(0.38, 0.09, 0.32), middle);
    m
}

/// Flat rings that face the camera, each a step weaker than the one inside it.
fn rings(color: Rgb) -> Mesh {
    const SIDES: u32 = 32;
    let light = LinearRgba::from(Color::srgb_u8((color >> 16) as u8, (color >> 8) as u8, color as u8));
    let (mut at, mut paint, mut faces) = (Vec::new(), Vec::new(), Vec::new());
    for (r, strong) in RINGS {
        let first = at.len() as u32;
        at.push([0.0, 0.0, 0.0]);
        for k in 0..SIDES {
            let (sin, cos) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            at.push([cos * r * 1.2, sin * r, 0.0]);
            faces.extend([first, first + 1 + k, first + 1 + (k + 1) % SIDES]);
        }
        paint.extend(vec![[light.red, light.green, light.blue, strong]; SIDES as usize + 1]);
    }
    let normals = vec![[0.0, 0.0, 1.0]; at.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, paint)
        .with_inserted_indices(Indices::U32(faces))
}

/// Gives every new lens its light.
fn put(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut air: ResMut<Assets<StandardMaterial>>,
    mut made: Local<Option<([Handle<Mesh>; 2], Handle<StandardMaterial>)>>,
    fresh: Query<(Entity, &Lens), Added<Lens>>,
) {
    for (lens, side) in &fresh {
        let (rings, air) = made.get_or_insert_with(|| {
            let thin = StandardMaterial { unlit: true, fog_enabled: false, alpha_mode: AlphaMode::Add, cull_mode: None, ..default() };
            (COLORS.map(|c| meshes.add(rings(c.0))), air.add(thin))
        });
        commands.spawn((Rings, Mesh3d(rings[usize::from(side.0 > 0.0)].clone()), MeshMaterial3d(air.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster, ChildOf(lens)));
        commands.spawn((Pool, balls::light(false, colors(side.0).0, 0.0, POOL.1), Transform::from_xyz(0.0, 0.25, 0.0), Visibility::Hidden, ChildOf(lens)));
    }
}

type Car = (Without<Rings>, Without<Lens>, Without<Eye>);

fn shine(
    (game, settings): (Res<Game>, Res<Settings>),
    eye: Single<&Transform, With<Eye>>,
    cars: Query<(&Transform, Has<PlayerCar>), Car>,
    lenses: Query<(&Lens, &Transform, &ChildOf, &Children), Without<Rings>>,
    mut rings: Query<(&mut Transform, &mut Visibility), (With<Rings>, Without<Lens>, Without<Eye>)>,
    mut pools: Query<(&mut PointLight, &mut Visibility), (With<Pool>, Without<Rings>)>,
) {
    // Whoever sits right under them sees the light on the street, but no lamps.
    let inside = !matches!(scene::view(&game, &settings), View::Chase | View::Far);
    // Bright as it comes on, and then a little less.
    let strong = 1.0 - 0.45 * (game.world.time * 1.5).fract();
    for (_, place, car, children) in &lenses {
        let Ok((car, own)) = cars.get(car.parent()) else { continue };
        let on = place.scale.x > 0.5;
        let shown = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
        for child in children.iter() {
            if let Ok((mut light, mut visible)) = pools.get_mut(child) {
                visible.set_if_neq(shown(on));
                if on {
                    light.intensity = POOL.0 * 4.0 * std::f32::consts::PI * strong * if own && inside { 0.5 } else { 1.0 };
                }
            }
            let Ok((mut at, mut visible)) = rings.get_mut(child) else { continue };
            visible.set_if_neq(shown(on && !(own && inside)));
            if on {
                let to = eye.translation - car.transform_point(place.translation);
                let size = (to.length() / FAR.0).clamp(1.0, FAR.1) * (0.75 + 0.25 * strong);
                // A little towards the camera, or the roof would cut through them.
                *at = Transform { translation: car.rotation.inverse() * to.normalize_or_zero() * 0.5, rotation: car.rotation.inverse() * eye.rotation, scale: Vec3::splat(size) };
            }
        }
    }
}
