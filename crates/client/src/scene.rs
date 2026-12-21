//! Everything you see. Simple flat boxes: the prototype is about feel, not art.

use bevy::{
    camera::Exposure,
    light::{CascadeShadowConfigBuilder, GlobalAmbientLight, NotShadowCaster},
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
    text::FontSize,
};
use sim::{
    BACKSTOP, BALL_RADIUS, BallEvent, COURSE_LENGTH, HALF_ROAD, HOLE_HALF_SIZE, HOLE_MAX_SPEED,
    Kind, LANE_WIDTH, LANES, PAR, PAR_TIME, Phase, STROKE_SECONDS,
};

use crate::{Game, SPACINGS, input::Controls};

const SKY: Color = Color::srgb(0.98, 0.76, 0.56);
/// Nothing else in the scene uses this color.
const BALL: Color = Color::srgb(1.0, 0.05, 0.5);

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Draw;

#[derive(Component)]
struct PlayerCar;
#[derive(Component)]
struct BallMesh;
#[derive(Component)]
struct BallMarker;
/// Index into the traffic list.
#[derive(Component)]
struct TrafficBody(usize);
#[derive(Component)]
enum Label {
    Left,
    Right,
    Middle,
    Help,
}

#[derive(Resource)]
struct Look {
    cube: Handle<Mesh>,
    paints: Vec<Handle<StandardMaterial>>,
    glass: Handle<StandardMaterial>,
    trailer: Handle<StandardMaterial>,
    tail: Handle<StandardMaterial>,
    /// Which traffic is currently spawned.
    shown: Option<(u64, usize)>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, |mut store: ResMut<GizmoConfigStore>| {
        store.config_mut::<DefaultGizmoConfigGroup>().0.line.width = 6.0;
    })
    .insert_resource(ClearColor(SKY))
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.75, 0.7, 1.0),
            brightness: 900.0,
            ..default()
        })
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (spawn_traffic, place, camera, aim_line, labels).chain().in_set(Draw),
        );
}

/// Course coordinates to Bevy's, where forward is -z.
fn at(x: f32, y: f32, s: f32) -> Vec3 {
    Vec3::new(x, y, -s)
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let cube = meshes.add(Cuboid::default());
    let mut flat = |r: f32, g: f32, b: f32| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            ..default()
        })
    };
    let asphalt = flat(0.17, 0.15, 0.26);
    let paint = flat(0.96, 0.92, 0.84);
    let barrier = flat(0.85, 0.8, 0.76);
    let grass = flat(0.72, 0.55, 0.3);
    let hole = flat(0.02, 0.02, 0.04);
    let funnel = flat(0.2, 0.5, 0.45);
    let trunk = flat(0.35, 0.2, 0.25);
    let leaves = flat(0.75, 0.35, 0.3);
    let player = flat(0.1, 0.62, 0.6);
    let glass = flat(0.1, 0.09, 0.18);
    let trailer = flat(0.93, 0.88, 0.8);
    let paints = [
        (0.85, 0.3, 0.2),
        (0.95, 0.9, 0.8),
        (0.35, 0.55, 0.8),
        (0.3, 0.45, 0.35),
        (0.95, 0.7, 0.25),
        (0.5, 0.35, 0.55),
    ]
    .map(|(r, g, b)| flat(r, g, b))
    .to_vec();
    let mut glow = |r: f32, g: f32, b: f32| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            unlit: true,
            ..default()
        })
    };
    let ball = glow(1.0, 0.05, 0.5);
    let tail = glow(0.95, 0.1, 0.1);
    let beacon = glow(0.0, 0.5, 0.42);

    let mut block = |mat: &Handle<StandardMaterial>, pos: Vec3, size: Vec3| {
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(pos).with_scale(size),
        ));
    };
    // The road is cut into pieces so the camera can skip what it can't see.
    let (first, last) = (-1000, COURSE_LENGTH as i32 + 1500);
    for start in (first..last).step_by(100) {
        let mid = start as f32 + 50.0;
        block(&asphalt, at(0.0, -0.05, mid), Vec3::new(HALF_ROAD * 2.0, 0.1, 100.0));
        block(&grass, at(0.0, -0.4, mid), Vec3::new(1600.0, 0.5, 100.0));
        for side in [-1.0, 1.0] {
            block(&barrier, at(side * (HALF_ROAD + 0.2), 0.4, mid), Vec3::new(0.4, 0.8, 100.0));
            let edge = LANES as f32 * LANE_WIDTH / 2.0 + 0.15;
            block(&paint, at(side * edge, 0.01, mid), Vec3::new(0.18, 0.02, 100.0));
        }
        for dash in 0..5 {
            for line in 1..LANES {
                let x = (line as f32 - LANES as f32 / 2.0) * LANE_WIDTH;
                let s = start as f32 + dash as f32 * 20.0 + 4.0;
                block(&paint, at(x, 0.01, s), Vec3::new(0.16, 0.02, 7.0));
            }
        }
        for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            for k in 0..2 {
                let n = ((start * 7 + k * 53 + i as i32 * 31).rem_euclid(97)) as f32;
                let (x, s) = (side * (16.0 + n * 0.5), start as f32 + k as f32 * 50.0 + n * 0.4);
                let h = 4.0 + n * 0.05;
                block(&trunk, at(x, h * 0.3, s), Vec3::new(0.6, h * 0.8, 0.6));
                block(&leaves, at(x, h, s), Vec3::new(4.5, h * 0.7, 4.5));
            }
        }
    }
    block(
        &funnel,
        at(0.0, 0.004, COURSE_LENGTH - sim::FUNNEL_LENGTH / 2.0),
        Vec3::new(HALF_ROAD * 2.0, 0.01, sim::FUNNEL_LENGTH),
    );
    let hole_size = HOLE_HALF_SIZE * 2.0;
    block(&paint, at(0.0, 0.012, COURSE_LENGTH), Vec3::new(hole_size + 0.8, 0.02, hole_size + 0.8));
    block(&hole, at(0.0, 0.025, COURSE_LENGTH), Vec3::new(hole_size, 0.02, hole_size));
    // The wall sits above traffic height; only the ball treats it as solid.
    block(&barrier, at(0.0, 7.0, BACKSTOP + 0.5), Vec3::new(HALF_ROAD * 2.0, 4.0, 1.0));

    commands.spawn((
        Mesh3d(cube.clone()),
        MeshMaterial3d(beacon),
        Transform::from_translation(at(0.0, 40.0, COURSE_LENGTH)).with_scale(Vec3::new(0.7, 80.0, 0.7)),
        NotShadowCaster,
    ));
    // Hovers over the ball so it can be found behind traffic.
    commands.spawn((
        Mesh3d(cube.clone()),
        MeshMaterial3d(ball.clone()),
        Transform::default(),
        NotShadowCaster,
        BallMarker,
    ));
    commands.spawn((
        Mesh3d(meshes.add(Sphere::new(BALL_RADIUS).mesh().ico(3).unwrap())),
        MeshMaterial3d(ball),
        Transform::default(),
        BallMesh,
    ));
    commands.spawn((PlayerCar, Transform::default(), Visibility::default())).with_children(|car| {
        let mut part = |mat: &Handle<StandardMaterial>, pos: Vec3, size: Vec3| {
            car.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(pos).with_scale(size),
            ));
        };
        part(&player, Vec3::new(0.0, 0.55, 0.0), Vec3::new(1.9, 0.6, 4.4));
        part(&glass, Vec3::new(0.0, 1.05, 0.3), Vec3::new(1.6, 0.5, 2.2));
        part(&player, Vec3::new(0.0, 1.32, 0.3), Vec3::new(1.5, 0.08, 1.9));
        for side in [-1.0, 1.0] {
            part(&tail, Vec3::new(side * 0.65, 0.65, 2.21), Vec3::new(0.4, 0.16, 0.04));
            for end in [-1.35, 1.35] {
                part(&glass, Vec3::new(side * 0.85, 0.33, end), Vec3::new(0.28, 0.66, 0.66));
            }
        }
    });

    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.87, 0.7),
            illuminance: 9000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder { maximum_distance: 160.0, ..default() }.build(),
        Transform::from_xyz(-6.0, 7.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Camera3d::default(),
        Exposure::default(),
        Projection::Perspective(PerspectiveProjection { far: 2500.0, ..default() }),
        Transform::default(),
        DistanceFog {
            color: SKY,
            falloff: FogFalloff::Linear { start: 250.0, end: 1100.0 },
            ..default()
        },
    ));

    let mut label = |label: Label, size: f32, node: Node, justify: Justify| {
        let help = matches!(label, Label::Help);
        commands.spawn((
            Text::new(""),
            TextFont { font_size: FontSize::Px(size), ..default() },
            TextColor(if help { Color::srgb(0.96, 0.92, 0.84) } else { Color::srgb(0.12, 0.08, 0.2) }),
            BackgroundColor(if help { Color::srgba(0.1, 0.08, 0.18, 0.8) } else { Color::NONE }),
            TextLayout::justify(justify),
            Node { position_type: PositionType::Absolute, ..node },
            label,
        ));
    };
    label(Label::Left, 26.0, Node { left: px(28), top: px(20), ..default() }, Justify::Left);
    label(Label::Right, 26.0, Node { right: px(28), top: px(20), ..default() }, Justify::Right);
    label(
        Label::Middle,
        46.0,
        Node { width: percent(100), top: percent(20), ..default() },
        Justify::Center,
    );
    label(Label::Help, 17.0, Node { left: px(0), bottom: px(0), padding: UiRect::all(px(10)), ..default() }, Justify::Left);

    commands.insert_resource(Look { cube, paints, glass, trailer, tail, shown: None });
}

fn spawn_traffic(
    mut commands: Commands,
    game: Res<Game>,
    mut look: ResMut<Look>,
    old: Query<Entity, With<TrafficBody>>,
) {
    let key = (game.seed, game.density);
    if look.shown == Some(key) {
        return;
    }
    look.shown = Some(key);
    for e in &old {
        commands.entity(e).despawn();
    }
    for (i, v) in game.world.traffic.vehicles.iter().enumerate() {
        let (hw, h, hl) = v.kind.size();
        let (w, l) = (hw * 2.0, hl * 2.0);
        let paint = &look.paints[v.color as usize % look.paints.len()];
        commands
            .spawn((TrafficBody(i), Transform::default(), Visibility::Hidden))
            .with_children(|body| {
                let mut part = |mat: &Handle<StandardMaterial>, pos: Vec3, size: Vec3| {
                    body.spawn((
                        Mesh3d(look.cube.clone()),
                        MeshMaterial3d(mat.clone()),
                        Transform::from_translation(pos).with_scale(size),
                    ));
                };
                match v.kind {
                    Kind::Truck => {
                        part(paint, Vec3::new(0.0, 1.6, -hl + 1.2), Vec3::new(w, 2.6, 2.4));
                        part(
                            &look.trailer,
                            Vec3::new(0.0, h / 2.0 + 0.4, 1.4),
                            Vec3::new(w, h - 0.8, l - 2.8),
                        );
                        part(&look.glass, Vec3::new(0.0, 0.45, 0.5), Vec3::new(w * 0.9, 0.8, l * 0.85));
                    }
                    Kind::Van => {
                        part(paint, Vec3::new(0.0, h / 2.0 + 0.15, 0.0), Vec3::new(w, h - 0.3, l));
                        part(&look.glass, Vec3::new(0.0, h * 0.72, 0.1), Vec3::new(w + 0.02, 0.5, l * 0.85));
                    }
                    Kind::Car => {
                        part(paint, Vec3::new(0.0, 0.58, 0.0), Vec3::new(w, 0.7, l));
                        part(&look.glass, Vec3::new(0.0, 1.12, 0.2), Vec3::new(w * 0.85, 0.5, l * 0.5));
                        part(paint, Vec3::new(0.0, 1.4, 0.2), Vec3::new(w * 0.8, 0.08, l * 0.45));
                    }
                }
                for side in [-1.0, 1.0] {
                    part(
                        &look.tail,
                        Vec3::new(side * hw * 0.72, 0.75, hl + 0.01),
                        Vec3::new(0.35, 0.18, 0.04),
                    );
                }
            });
    }
}

fn place(
    game: Res<Game>,
    mut car: Single<
        (&mut Transform, &mut Visibility),
        (With<PlayerCar>, Without<TrafficBody>, Without<BallMesh>, Without<BallMarker>),
    >,
    mut ball: Single<&mut Transform, (With<BallMesh>, Without<TrafficBody>)>,
    mut marker: Single<&mut Transform, (With<BallMarker>, Without<TrafficBody>, Without<BallMesh>)>,
    mut traffic: Query<(&TrafficBody, &mut Transform, &mut Visibility)>,
) {
    let w = &game.world;
    let (transform, visible) = &mut *car;
    transform.translation = at(w.car.x, 0.0, w.car.s);
    transform.rotation = if w.crashed > 0.0 {
        // Skids partly sideways and stops, instead of spinning round.
        let t = 1.0 - w.crashed / sim::CRASH_SECONDS;
        Quat::from_rotation_y(1.1 * (1.0 - (1.0 - t).powi(3)))
    } else {
        Quat::from_rotation_y(-w.car.yaw * 1.5) * Quat::from_rotation_z(w.car.slip * 0.03)
    };
    let blink = w.phase == Phase::Playing && w.invulnerable > 0.3 && w.clock > 5.0;
    **visible = if blink && (w.time * 12.0) as i32 % 2 == 0 {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    let spin = Quat::from_rotation_x(-w.ball.vel.s * 0.012);
    ball.translation = at(w.ball.pos.x, w.ball.pos.y, w.ball.pos.s);
    ball.rotation = (spin * ball.rotation).normalize();
    // Grows with distance so it stays visible, and shrinks away up close.
    let far = ((w.ball.pos.s - w.car.s - 15.0) / 200.0).clamp(0.0, 1.5);
    marker.translation = ball.translation + Vec3::Y * (5.0 + far * 7.0);
    marker.scale = Vec3::new(0.25 + far * 0.9, 3.0 + far * 12.0, 0.25 + far * 0.9) * far.min(0.1) * 10.0;

    for (body, mut t, mut v) in &mut traffic {
        let s = w.traffic.position(body.0, w.time);
        let near = (-80.0..1100.0).contains(&(s - w.car.s));
        v.set_if_neq(if near { Visibility::Inherited } else { Visibility::Hidden });
        if near {
            t.translation = at(w.traffic.vehicles[body.0].x, 0.0, s);
        }
    }
}

fn camera(
    game: Res<Game>,
    time: Res<Time<Real>>,
    mut camera: Single<(&mut Transform, &mut Projection), With<Camera3d>>,
    mut smooth: Local<(f32, f32)>,
) {
    let car = &game.world.car;
    let dt = time.delta_secs().min(0.05);
    let (x, fov) = &mut *smooth;
    *x += (car.x - *x) * (dt * 9.0).min(1.0);
    let want = 58.0 + car.speed * 0.32 + if car.boosting { 7.0 } else { 0.0 };
    if *fov == 0.0 {
        *fov = want;
    }
    *fov += (want - *fov) * (dt * 4.0).min(1.0);

    let t = time.elapsed_secs();
    let shake = game.shake * 0.18 + (car.speed / 95.0).powi(3) * 0.025;
    let jitter = Vec3::new((t * 71.0).sin(), (t * 93.0).cos(), 0.0) * shake;
    let (transform, projection) = &mut *camera;
    **transform = Transform::from_translation(at(*x * 0.92, 2.7, car.s - 7.2) + jitter)
        .looking_at(at(*x * 0.96, 1.5, car.s + 14.0) + jitter * 0.5, Vec3::Y);
    if let Projection::Perspective(p) = &mut **projection {
        p.fov = (*fov).to_radians().min(1.75);
    }
}

/// Shows where the ball will go if you hit it as you are driving now.
fn aim_line(game: Res<Game>, controls: Res<Controls>, mut gizmos: Gizmos) {
    let w = &game.world;
    let to_ball = w.ball.pos.s - w.car.s;
    if w.phase == Phase::Done || w.crashed > 0.0 || !(0.0..240.0).contains(&to_ball) {
        return;
    }
    // Aim from where the car will be when it gets there.
    let mut car = w.car;
    let closing = (car.speed - w.ball.vel.s).max(1.0);
    let seconds = (to_ball / closing).min(1.5);
    car.x += car.velocity_x() * seconds;
    let reach = sim::CAR_HALF_WIDTH + BALL_RADIUS;
    let will_hit = (w.ball.pos.x - car.x).abs() < reach && car.speed > w.ball.vel.s;
    if !will_hit {
        let color = Color::srgb(0.95, 0.9, 0.85);
        gizmos.line(
            at(w.ball.pos.x, 0.15, w.ball.pos.s - 25.0),
            at(w.ball.pos.x, 0.15, w.ball.pos.s),
            color,
        );
        return;
    }
    let lob = controls.drive.lob && !game.bot;
    let (path, end) = sim::predict(w.ball.pos, sim::shot(&car, w.ball.pos.x, lob), 20.0);
    let color = if end == BallEvent::Holed {
        Color::srgb(0.1, 1.0, 0.4)
    } else {
        BALL
    };
    for pair in path.chunks_exact(2) {
        gizmos.line(at(pair[0].x, pair[0].y, pair[0].s), at(pair[1].x, pair[1].y, pair[1].s), color);
    }
    if let Some(p) = path.last() {
        gizmos.line(at(p.x, 0.0, p.s), at(p.x, 14.0, p.s), color);
    }
}

fn labels(game: Res<Game>, controls: Res<Controls>, mut labels: Query<(&Label, &mut Text)>) {
    let w = &game.world;
    let bar = |v: f32| {
        let n = (v * 12.0).round() as usize;
        format!("{}{}", "#".repeat(n), "-".repeat(12 - n))
    };
    for (label, mut text) in &mut labels {
        let new = match label {
            Label::Left => format!(
                "{:.0} km/h\nBoost {}\nBall {:.0} m\nHole {:.0} m",
                w.car.speed * 3.6,
                bar(w.boost),
                w.ball.pos.s - w.car.s,
                (COURSE_LENGTH - w.ball.pos.s).max(0.0),
            ),
            Label::Right => format!(
                "Strokes {}  (par {PAR})\nTime {:.1}\nScore {:.1}  (target {:.0})\n{}",
                w.strokes,
                w.clock,
                w.score(),
                PAR_TIME + PAR as f32 * STROKE_SECONDS,
                game.best.map_or(String::new(), |b| format!("Best {b:.1}")),
            ),
            Label::Middle => match w.phase {
                _ if game.paused => "Paused: click the window".into(),
                Phase::Ready(left) => format!("{:.0}\nHit the ball down the road", left.ceil()),
                Phase::Done => format!(
                    "IN THE HOLE!\n{:.1}s + {} strokes = {:.1}\nR to play again",
                    w.clock,
                    w.strokes,
                    w.score()
                ),
                Phase::Playing if game.message.1 > 0.0 => game.message.0.clone(),
                Phase::Playing if COURSE_LENGTH - w.ball.pos.s < 400.0 => {
                    format!("Hole speed limit {:.0} km/h", HOLE_MAX_SPEED * 3.6)
                }
                Phase::Playing => String::new(),
            },
            Label::Help => format!(
                "{}\nW/S or pedals: gas and brake   A/D or wheel: steer   Space or right paddle: boost   \
                 Shift or left paddle: lob\nR restart   N new traffic   T traffic: {}   B bot: {}   \
                 [ ] wheel strength: {:.0}%   P swap gas and brake{}   Esc quit",
                controls.wheel.device.as_deref().unwrap_or("No wheel found, using keyboard"),
                SPACINGS[game.density].1,
                if game.bot { "on" } else { "off" },
                controls.strength * 100.0,
                if controls.swap_pedals { " (swapped)" } else { "" },
            ),
        };
        if text.0 != new {
            text.0 = new;
        }
    }
}
