//! A graphics card needs a program for every kind of surface, and it is only made ready the first
//! time that such a surface is drawn. On a Mac the picture stops for that, up to a third of a
//! second for the first smoke. So everything that is seen only now and then is drawn right
//! at the start, too small or too thin to see, while nobody drives yet.
//!
//! The first start after an update takes a few seconds for that, in which there is nothing to see but the color of
//! the haze. So a plain page is in front until everything is ready.

use bevy::{
    camera::visibility::{NoFrustumCulling, RenderLayers},
    light::NotShadowCaster,
    prelude::*,
    render::{Render, RenderApp, RenderSystems, render_resource::PipelineCache},
};
use std::{
    f32::consts::TAU,
    sync::{Arc, atomic::{AtomicU32, Ordering::Relaxed}},
    time::Instant,
};

use crate::{
    art::{Ink, Shape},
    crowd::{self, Lively},
    hud,
    menu::ui::Fonts,
    net::view::Ghost,
    scene::SHADE,
};

/// Pictures in a row for which nothing may be missing. What is drawn first can need something else.
const PICTURES: u32 = 24;
/// Seconds after which it goes on without. Something is broken then, but maybe not everything.
const LONGEST: f32 = 20.0;
/// Seconds until the page says why, and those in which it goes away.
const PATIENCE: f32 = 0.8;
const FADE: f32 = 0.25;

#[derive(Resource)]
pub struct Warming {
    ready: u32,
    since: Instant,
    /// What the graphics card still has to get ready, as the thread that draws last saw it.
    missing: Arc<AtomicU32>,
}

#[derive(Resource)]
struct Missing(Arc<AtomicU32>);

/// The page, and since when it has not been needed.
#[derive(Component)]
struct Page {
    over: Option<Instant>,
    /// The most that was ever missing at once, and how much of the stripe is painted.
    most: u32,
    done: f32,
}

/// What is on the page, in its own color.
#[derive(Component)]
struct Part(Color);

/// The stripe behind the ball, and the ball that paints it.
#[derive(Component)]
struct Stripe;

#[derive(Component)]
struct Ball;

/// How long the stripe gets, how thick it is and how large the ball is, in hundredths of the picture's height.
const LONG: f32 = 38.0;
const THICK: f32 = 0.8;
const ROUND: f32 = 3.8;
/// How wide a dimple is on a ball that is 1 wide.
const DENT: f32 = 0.15;

impl Warming {
    /// Whoever hides something until it is needed leaves it there for now.
    pub fn is_on(&self) -> bool {
        self.ready < PICTURES
    }

    /// Whether something may be missing from the picture, now or later.
    pub fn lacks(&self) -> bool {
        self.is_on() || self.missing.load(Relaxed) > 0
    }
}

#[derive(Component)]
struct Sample;

pub fn plugin(app: &mut App) {
    let missing = Arc::new(AtomicU32::new(0));
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(Missing(missing.clone())).add_systems(Render, tell.in_set(RenderSystems::Cleanup));
    }
    app.insert_resource(Warming { ready: 0, since: Instant::now(), missing })
        .add_systems(Startup, lay_out)
        .add_systems(Update, line)
        .add_systems(Last, count);
}

/// The page is for people. Automated runs only wait.
pub fn page(app: &mut App) {
    // The fonts come with the rest of the menu.
    app.add_systems(PostStartup, cover).add_systems(Update, uncover);
}

fn tell(pipelines: Res<PipelineCache>, missing: Res<Missing>) {
    missing.0.store(pipelines.waiting_pipelines().count() as u32, Relaxed);
}

fn cover(mut commands: Commands, fonts: Res<Fonts>) {
    let all = Node { width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, row_gap: vh(3.2), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    let at = |x: f32, y: f32, wide: f32, high: f32| {
        Node { position_type: PositionType::Absolute, left: vh(x), top: vh(y), width: vh(wide), height: vh(high), border_radius: BorderRadius::MAX, ..default() }
    };
    let part = |color: Color| (Part(color), BackgroundColor(Color::NONE));
    commands.spawn((Page { over: None, most: 0, done: 0.0 }, all, BackgroundColor(PAGE), GlobalZIndex(i32::MAX))).with_children(|page| {
        page.spawn((
            Part(hud::CREAM),
            Text::new("Mixing the paint"),
            TextFont { font: fonts.bold.clone().into(), font_size: FontSize::Vh(3.6), ..default() },
            TextColor(Color::NONE),
        ));
        page.spawn(Node { width: vh(LONG), height: vh(ROUND + THICK), ..default() }).with_children(|line| {
            line.spawn((part(hud::DIM.with_alpha(0.22)), at(0.0, ROUND, LONG, THICK)));
            line.spawn((Stripe, part(hud::ACCENT), at(0.0, ROUND, 0.0, THICK)));
            line.spawn((Ball, part(hud::CREAM), at(-ROUND / 2.0, 0.0, ROUND, ROUND), UiTransform::default())).with_children(|ball| {
                // Six around one.
                let around = (0..6).map(|i| Vec2::from_angle(i as f32 * TAU / 6.0) * 0.31);
                for dimple in around.chain([Vec2::ZERO]) {
                    let (at_x, at_y) = (0.5 + dimple.x - DENT / 2.0, 0.5 + dimple.y - DENT / 2.0);
                    ball.spawn((part(DIMPLE), at(at_x * ROUND, at_y * ROUND, DENT * ROUND, DENT * ROUND)));
                }
            });
        });
    });
}

const PAGE: Color = Color::srgb(0.141, 0.102, 0.220);
const DIMPLE: Color = Color::srgb(0.78, 0.68, 0.62);

fn uncover(
    mut commands: Commands,
    (time, warming): (Res<Time<Real>>, Res<Warming>),
    page: Option<Single<(Entity, &mut Page, &mut BackgroundColor), Without<Part>>>,
    mut parts: Query<(&Part, Option<&mut TextColor>, Option<&mut BackgroundColor>)>,
    mut stripe: Query<&mut Node, (With<Stripe>, Without<Ball>)>,
    mut ball: Query<(&mut Node, &mut UiTransform), With<Ball>>,
) {
    let Some(page) = page else { return };
    let (entity, mut page, mut back) = page.into_inner();
    let mut shown = ((warming.since.elapsed().as_secs_f32() - PATIENCE) / FADE).clamp(0.0, 1.0);
    if !warming.is_on() {
        let left = 1.0 - page.over.get_or_insert_with(Instant::now).elapsed().as_secs_f32() / FADE;
        if left <= 0.0 {
            commands.entity(entity).despawn();
            return;
        }
        back.0 = PAGE.with_alpha(left);
        shown = shown.min(left);
    }
    for (part, text, fill) in &mut parts {
        let color = part.0.with_alpha(part.0.alpha() * shown);
        if let Some(mut text) = text {
            text.0 = color;
        } else if let Some(mut fill) = fill {
            fill.0 = color;
        }
    }
    let missing = warming.missing.load(Relaxed);
    page.most = page.most.max(missing);
    if shown <= 0.0 {
        return;
    }
    // It always rolls a little, never back, and only gets to the end with the last one.
    let dt = time.delta_secs().min(0.05);
    let real = if warming.is_on() { 0.97 * (1.0 - missing as f32 / page.most.max(1) as f32) } else { 1.0 };
    let step = (real - page.done).max(0.0) * 5.0 + (0.97 - page.done).max(0.0) * 0.12;
    page.done = (page.done + step * dt).min(1.0);
    let way = page.done * LONG;
    for mut node in &mut stripe {
        node.width = vh(way);
    }
    for (mut node, mut turned) in &mut ball {
        node.left = vh(way - ROUND / 2.0);
        turned.rotation = Rot2::radians(way / (ROUND / 2.0));
    }
}

fn lay_out(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut inks: ResMut<Assets<Ink>>,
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
    // What only throws a shadow. Its mesh has corners and nothing else.
    let shade = speck.shade(Vec3::Y).expect("it has a lid");
    commands.spawn((Sample, Mesh3d(meshes.add(shade)), MeshMaterial3d(inks.add(Ink::default())), Transform::default(), NoFrustumCulling, RenderLayers::layer(SHADE)));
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
    let late = warming.since.elapsed().as_secs_f32() > LONGEST;
    warming.ready = if late { PICTURES } else if warming.missing.load(Relaxed) > 0 { 0 } else { warming.ready + 1 };
    if !warming.is_on() {
        samples.iter().for_each(|e| commands.entity(e).despawn());
    }
}
