//! Draws the other players: their cars, balls and names. They thin out into
//! dots when they get close, so they never block the view.

use bevy::{
    material::AlphaMode,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::ShaderRef,
    text::FontSize,
};
use sim::{CarKind, Mode};

use super::{MAX_PLAYERS, Session, Status};
use crate::{
    Game,
    art::Rgb,
    scene::{self, BallMarker, BallMesh, Draw, Look, PlayerCar, TrailDot, at},
};

/// `Player::color` is an index into this list. Keep it in step with the menus.
pub const PLAYER_COLORS: [Rgb; protocol::COLORS as usize] =
    [0xFF1E8C, 0xFFC928, 0x22D3C5, 0xFFF6E4];

/// `Ink` with holes in it. 1 is solid, 0 is invisible.
#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
pub struct Ghost {
    #[uniform(0)]
    solid: Vec4,
}

impl Material for Ghost {
    fn fragment_shader() -> ShaderRef {
        "embedded://zoomer/shaders/ink.wesl".into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        "embedded://zoomer/shaders/ghost_prepass.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Mask(0.5)
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push("GHOST".into());
        }
        Ok(())
    }
}

/// Which remote player this belongs to, as an index into the models below.
#[derive(Component)]
struct Car(usize);
#[derive(Component)]
struct Ball(usize);
#[derive(Component)]
struct Tag(usize);
#[derive(Component)]
struct TagText(usize);

#[derive(Resource)]
struct Models {
    cars: Vec<Vec<Handle<Mesh>>>,
    balls: Vec<Handle<Mesh>>,
    /// Ball, marker and trail for the local player.
    own: Vec<[Handle<Mesh>; 3]>,
    own_cars: Vec<Vec<Handle<Mesh>>>,
}

const OTHERS: usize = MAX_PLAYERS - 1;

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Ghost>::default())
        .add_systems(Startup, setup)
        .add_systems(Update, (paint_own, cars, balls, tags).after(Draw));
}

fn color(rgb: Rgb) -> Color {
    Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ghosts: ResMut<Assets<Ghost>>,
    assets: Res<AssetServer>,
) {
    let mut garage = |paint: Rgb| -> Vec<Handle<Mesh>> {
        CarKind::ALL.iter().map(|&kind| meshes.add(scene::player_mesh(kind, paint))).collect()
    };
    let cars: Vec<_> = PLAYER_COLORS.into_iter().map(&mut garage).collect();
    let mut own_cars = cars.clone();
    // Outside multiplayer your car keeps its usual paint.
    own_cars.push(garage(scene::TEAL));
    let own = PLAYER_COLORS
        .into_iter()
        .chain([scene::PINK])
        .map(|c| {
            [
                meshes.add(scene::ball_mesh(c, true)),
                meshes.add(scene::arrow_mesh(c)),
                meshes.add(scene::puff(c, true)),
            ]
        })
        .collect();
    let balls = PLAYER_COLORS.map(|c| meshes.add(scene::ball_mesh(c, false))).to_vec();

    let font: Handle<Font> = assets.load("embedded://zoomer/fonts/Kanit-MediumItalic.ttf");
    for i in 0..OTHERS {
        commands.spawn((
            Car(i),
            Mesh3d(cars[0][0].clone()),
            MeshMaterial3d(ghosts.add(Ghost::default())),
            Transform::default(),
            Visibility::Hidden,
        ));
        commands.spawn((
            Ball(i),
            Mesh3d(balls[0].clone()),
            MeshMaterial3d(ghosts.add(Ghost::default())),
            Transform::default(),
            Visibility::Hidden,
        ));
        commands.spawn((
            Tag(i),
            Node {
                position_type: PositionType::Absolute,
                padding: UiRect::axes(px(8), px(0)),
                border: UiRect::bottom(px(3)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.14, 0.11, 0.23, 0.8)),
            BorderColor::all(Color::WHITE),
            GlobalZIndex(-1),
            Visibility::Hidden,
            children![(
                TagText(i),
                Text::new(""),
                TextFont { font: font.clone().into(), font_size: FontSize::Px(17.0), ..default() },
                TextColor(Color::srgb(0.98, 0.92, 0.81)),
            )],
        ));
    }
    commands.insert_resource(Models { cars, balls, own, own_cars });
}

fn in_match(session: &Session) -> bool {
    matches!(session.status, Status::Playing | Status::Results)
}

fn color_of(session: &Session, id: u8) -> usize {
    let players = session.room.iter().flat_map(|r| &r.players);
    let color = players.into_iter().find(|p| p.id == id).map_or(0, |p| p.color as usize);
    color.min(PLAYER_COLORS.len() - 1)
}

/// In a match your car, ball, marker and trail take your own color.
fn paint_own(
    game: Res<Game>,
    session: Res<Session>,
    models: Res<Models>,
    mut look: ResMut<Look>,
    mut shown: Local<Option<(usize, CarKind)>>,
    mut parts: Query<(
        &mut Mesh3d,
        Has<PlayerCar>,
        Has<BallMesh>,
        Has<BallMarker>,
        Has<TrailDot>,
    )>,
) {
    let mine = session.room.as_ref().filter(|_| in_match(&session));
    let paint = mine.map_or(PLAYER_COLORS.len(), |room| color_of(&session, room.you));
    let kind = game.world.car.kind;
    if *shown == Some((paint, kind)) {
        return;
    }
    *shown = Some((paint, kind));
    look.ball = PLAYER_COLORS.get(paint).copied().unwrap_or(scene::PINK);
    let [ball, marker, dot] = &models.own[paint];
    for (mut mesh, is_car, is_ball, is_marker, is_dot) in &mut parts {
        let new = match (is_car, is_ball, is_marker, is_dot) {
            (true, ..) => &models.own_cars[paint][kind.index() as usize],
            (_, true, ..) => ball,
            (_, _, true, _) => marker,
            (.., true) => dot,
            _ => continue,
        };
        mesh.0 = new.clone();
    }
}

fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn thin(ghosts: &mut Assets<Ghost>, material: &MeshMaterial3d<Ghost>, solid: f32) {
    if ghosts.get(&material.0).is_some_and(|g| (g.solid.x - solid).abs() > 0.004)
        && let Some(mut ghost) = ghosts.get_mut(&material.0)
    {
        ghost.solid.x = solid;
    }
}

fn cars(
    session: Res<Session>,
    models: Res<Models>,
    mut ghosts: ResMut<Assets<Ghost>>,
    camera: Single<&Transform, (With<Camera3d>, Without<Car>)>,
    mut cars: Query<
        (&Car, &mut Mesh3d, &MeshMaterial3d<Ghost>, &mut Transform, &mut Visibility),
        Without<Camera3d>,
    >,
) {
    for (car, mut mesh, material, mut t, mut visible) in &mut cars {
        let remote = session.remotes.get(car.0).filter(|_| in_match(&session));
        let Some(r) = remote else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        let place = at(r.car.x, 0.0, r.car.s);
        // Measured from the nearest end, since a bus is long.
        let distance = camera.translation.distance(place) - r.kind.spec().half_length;
        let solid = smooth(5.0, 34.0, distance) * if r.crashed { 0.5 } else { 1.0 };
        visible.set_if_neq(if solid > 0.03 { Visibility::Inherited } else { Visibility::Hidden });
        thin(&mut ghosts, material, solid);
        let want = &models.cars[color_of(&session, r.id)][r.kind.index() as usize];
        if mesh.0 != *want {
            mesh.0 = want.clone();
        }
        t.translation = place;
        t.rotation = Quat::from_rotation_y(-r.yaw * 1.5);
    }
}

fn balls(
    game: Res<Game>,
    session: Res<Session>,
    models: Res<Models>,
    mut ghosts: ResMut<Assets<Ghost>>,
    camera: Single<&Transform, (With<Camera3d>, Without<Ball>)>,
    mut balls: Query<
        (&Ball, &mut Mesh3d, &MeshMaterial3d<Ghost>, &mut Transform, &mut Visibility),
        Without<Camera3d>,
    >,
) {
    let own = game.world.ball.pos;
    let own = at(own.x, own.y, own.s);
    for (ball, mut mesh, material, mut t, mut visible) in &mut balls {
        let remote = session.remotes.get(ball.0).filter(|r| {
            let players = session.room.iter().flat_map(|room| &room.players);
            let holed = players.into_iter().any(|p| p.id == r.id && p.result.is_some_and(|x| x.holed));
            in_match(&session) && game.mode == Mode::Golf && !holed
        });
        let Some(r) = remote else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        let place = at(r.ball.x, r.ball.y, r.ball.s);
        // Fainter near your own ball, so yours is always the one that stands out.
        let solid = smooth(6.0, 40.0, camera.translation.distance(place))
            * (0.25 + 0.65 * smooth(3.0, 25.0, own.distance(place)));
        visible.set_if_neq(if solid > 0.03 { Visibility::Inherited } else { Visibility::Hidden });
        thin(&mut ghosts, material, solid);
        let want = &models.balls[color_of(&session, r.id)];
        if mesh.0 != *want {
            mesh.0 = want.clone();
        }
        let moved = place.z - t.translation.z;
        t.rotation = (Quat::from_rotation_x(moved / sim::BALL_RADIUS * 0.3) * t.rotation).normalize();
        t.translation = place;
    }
}

fn tags(
    session: Res<Session>,
    camera: Single<(&Camera, &Transform), With<Camera3d>>,
    mut tags: Query<(&Tag, &mut Node, &ComputedNode, &mut BorderColor, &mut Visibility)>,
    mut texts: Query<(&TagText, &mut Text)>,
) {
    let (camera, eye) = *camera;
    let view = GlobalTransform::from(*eye);
    for (tag, mut node, size, mut border, mut visible) in &mut tags {
        let place = session.remotes.get(tag.0).filter(|_| in_match(&session)).and_then(|r| {
            let top = at(r.car.x, r.kind.spec().height + 0.7, r.car.s);
            // Not over cars beside or behind you, nor when too far to matter.
            let ahead = eye.translation.z - top.z;
            let spot = camera.world_to_viewport(&view, top).ok()?;
            (10.0..500.0).contains(&ahead).then_some((r, spot))
        });
        let Some((r, spot)) = place else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        visible.set_if_neq(Visibility::Inherited);
        let size = size.size() * size.inverse_scale_factor();
        node.left = px(spot.x - size.x / 2.0);
        node.top = px(spot.y - size.y);
        border.set_if_neq(BorderColor::all(color(PLAYER_COLORS[color_of(&session, r.id)])));
        let players = session.room.iter().flat_map(|room| &room.players);
        let name = players.into_iter().find(|p| p.id == r.id).map_or("", |p| &p.name);
        for (_, mut text) in texts.iter_mut().filter(|t| t.0.0 == tag.0) {
            if text.0 != name {
                text.0 = name.into();
            }
        }
    }
}
