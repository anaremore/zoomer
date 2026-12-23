//! A graphics card needs a program for every kind of surface, and it is only made ready the first
//! time that such a surface is drawn. On a Mac the picture stops for that, up to a third of a
//! second for the first smoke. So everything that is seen only now and then is drawn right
//! at the start, too small or too thin to see, while nobody drives yet.

use bevy::{camera::visibility::NoFrustumCulling, light::NotShadowCaster, prelude::*};

use crate::{
    art::Shape,
    crowd::{self, Lively},
    net::view::Ghost,
};

/// Pictures for which it goes on. A new one is not always complete at once.
const PICTURES: u32 = 24;

#[derive(Resource, Default)]
pub struct Warming(u32);

impl Warming {
    /// Whoever hides something until it is needed leaves it there for now.
    pub fn is_on(&self) -> bool {
        self.0 < PICTURES
    }
}

#[derive(Component)]
struct Sample;

pub fn plugin(app: &mut App) {
    app.init_resource::<Warming>().add_systems(Startup, lay_out).add_systems(Update, line).add_systems(Last, count);
}

fn lay_out(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ghosts: ResMut<Assets<Ghost>>,
    mut air: ResMut<Assets<StandardMaterial>>,
    mut lively: ResMut<Assets<Lively>>,
) {
    let mut speck = Shape::new();
    speck.cube(Vec3::ZERO, Vec3::splat(1e-3), 0x000000);
    // The audience is only drawn from nearby. Its meshes also say who is who.
    let guest = speck.build();
    let nobody = vec![[0.0f32; 2]; guest.count_vertices()];
    let guest = meshes.add(guest.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, nobody));
    commands.spawn((Sample, Mesh3d(guest), MeshMaterial3d(lively.add(crowd::calm())), Transform::default(), NoFrustumCulling));
    let speck = meshes.add(speck.build());
    commands.spawn((
        Sample,
        Mesh3d(speck.clone()),
        MeshMaterial3d(ghosts.add(Ghost::thinned(1.0))),
        Transform::default(),
        NoFrustumCulling,
    ));
    // Beams of light and clear water, whose meshes have colors, and the light of the helicopter, whose has none.
    let cone = meshes.add(Cone { radius: 1e-3, height: 1e-3 });
    for (mesh, alpha_mode) in [(&speck, AlphaMode::Add), (&speck, AlphaMode::Blend), (&cone, AlphaMode::Add)] {
        let thin = StandardMaterial { unlit: true, fog_enabled: alpha_mode == AlphaMode::Blend, alpha_mode, cull_mode: None, ..default() };
        // Like the real ones, so no shadows are made ready for nothing.
        commands.spawn((Sample, Mesh3d(mesh.clone()), MeshMaterial3d(air.add(thin)), Transform::default(), NoFrustumCulling, NotShadowCaster));
    }
}

/// The line that shows where the ball will go. It is as wide wherever it is, so this one is clear.
fn line(warming: Res<Warming>, mut gizmos: Gizmos) {
    if warming.is_on() {
        gizmos.line(Vec3::ZERO, Vec3::X * 1e-3, Color::srgba(1.0, 1.0, 1.0, 1e-3));
    }
}

fn count(mut commands: Commands, mut warming: ResMut<Warming>, samples: Query<Entity, With<Sample>>) {
    if !warming.is_on() {
        return;
    }
    warming.0 += 1;
    if !warming.is_on() {
        samples.iter().for_each(|e| commands.entity(e).despawn());
    }
}
