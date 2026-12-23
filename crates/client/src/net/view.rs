//! Draws the other players: their cars, balls and names. They thin out into
//! dots when they get close, so they never block the view.

use std::collections::VecDeque;

use bevy::{
    light::NotShadowCaster,
    material::AlphaMode,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::ShaderRef,
    text::FontSize,
};
use sim::CarKind;

use super::{MAX_PLAYERS, Session, Status};
use crate::{
    Game,
    clips::{self, Cast, Told},
    bikes::Stance,
    people::{Character, seat},
    art::{Palette, Rgb, Shape},
    emotes::{self, Emotes},
    garage,
    hud::ACCENT,
    menu::INK,
    plate::Plate,
    rides,
    scene::{self, BallMarker, BallMesh, Draw, Eye, Look, TrailDot},
    settings::Settings,
    shop::{Shelf, Wear},
    trim,
    track::{at, lying},
    voice::Voice,
    wear,
};

/// `Player::color` is an index into this list.
pub const COLORS: [Rgb; protocol::COLORS as usize] = {
    let [a, b, c, d] = crate::settings::PLAYER_COLORS;
    [a.1, b.1, c.1, d.1]
};

/// `Ink` with holes in it. 1 is solid, 0 is invisible.
#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
pub struct Ghost {
    #[uniform(0)]
    solid: Vec4,
    #[uniform(1)]
    pub look: Palette,
}

impl Ghost {
    /// With this share of it left.
    pub fn thinned(solid: f32) -> Self {
        Self { solid: Vec4::splat(solid), ..Self::default() }
    }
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

/// What people who are ghosts are made of.
#[derive(Resource)]
pub struct Haze(pub Handle<Ghost>);

/// Which remote player this belongs to, as an index into `Session::remotes`.
#[derive(Component)]
pub struct Car(pub usize);

/// Puts the others where they are.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Remotes;
/// A wheel of a remote car: which player, and which one of `garage::turning`, or `GLOW`.
#[derive(Component)]
struct Wheel(usize, usize);
/// The ball of another player, as an index into `World::guests`.
#[derive(Component)]
pub struct Ball(pub usize);
/// A piece of the trail that somebody bought: whose, and which one from the front.
#[derive(Component)]
struct Bit(usize, usize);
/// A police lamp of a remote car: which player, and left (-1) or right (1).
#[derive(Component)]
struct Lamp(usize, f32);
#[derive(Component)]
struct Tag(usize);
/// The box with the name in it, and the name itself.
#[derive(Component)]
struct NameBox(usize);
#[derive(Component)]
struct TagText(usize);
/// Shown while that player talks.
#[derive(Component)]
struct TalkIcon(usize);
/// Where cars can touch: filled while this one is solid for us, and empty while we would drive
/// through it.
#[derive(Component)]
struct SolidSign(usize);
/// A ready-made phrase over the car, and its words.
#[derive(Component)]
struct Bubble(usize);
#[derive(Component)]
struct BubbleText(usize);

/// Seconds a phrase stays over the car.
const BUBBLE: f32 = 4.0;

#[derive(Resource)]
struct Models {
    /// By color and then kind of car, and the loose wheels of each kind.
    cars: Vec<Vec<Handle<Mesh>>>,
    wheels: Vec<Vec<(Vec3, Handle<Mesh>)>>,
    balls: Vec<Handle<Mesh>>,
}

/// The number of the light under a car, after its wheels.
const GLOW: usize = 4;
const OTHERS: usize = MAX_PLAYERS - 1;
/// Pieces of a trail behind the ball of somebody else.
const BITS: usize = 9;

/// The meshes of those who have on something from the shop.
#[derive(Resource, Default)]
struct Dressed([Dress; OTHERS]);

#[derive(Default)]
struct Dress {
    /// The car they are in: what it is, its paint without a bought one, and what it has on.
    car: Option<(CarKind, Rgb, Wear)>,
    body: Handle<Mesh>,
    wheels: Vec<(Vec3, Handle<Mesh>)>,
    glow: Option<Handle<Mesh>>,
    /// Their color, and what their ball has on.
    ball: Option<(usize, Wear)>,
    marked: Handle<Mesh>,
    trail: Vec<Handle<Mesh>>,
    /// Seconds until it may change again, so that nobody can keep us busy with it.
    rest: f32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Dressed>()
        .add_systems(Startup, setup)
        .add_systems(Update, (paint_own, dress).chain().before(Draw).in_set(Cast))
        .add_systems(Update, (cars.in_set(Remotes), drivers, wheels, lamps, balls.in_set(Remotes), trails).after(Draw).in_set(Cast))
        // They stay where the photo of the game has them.
        .add_systems(Update, tags.after(Draw).in_set(Told).run_if(not(clips::is_drawing)));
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
    let mut models = |paint: Rgb| -> Vec<Handle<Mesh>> {
        CarKind::GARAGE.iter().map(|&kind| meshes.add(garage::loaded(kind, paint).build())).collect()
    };
    let cars: Vec<_> = COLORS.into_iter().map(&mut models).collect();
    let wheels: Vec<_> = CarKind::GARAGE
        .iter()
        .map(|&kind| {
            let wheels = garage::turning(kind).into_iter();
            wheels.map(|(home, wheel)| (home, meshes.add(wheel.build()))).collect::<Vec<_>>()
        })
        .collect();
    let balls = COLORS.map(|c| meshes.add(scene::ball_mesh(c, false))).to_vec();

    let lamps = [0xFF3B46, 0x4C8DFF].map(|c| {
        let mut lamp = Shape::new();
        lamp.glowing().cube(Vec3::ZERO, Vec3::new(0.6, 0.2, 0.3), c);
        meshes.add(lamp.build())
    });
    let font: Handle<Font> = assets.load("embedded://zoomer/fonts/Kanit-MediumItalic.ttf");
    let bold: Handle<Font> = assets.load("embedded://zoomer/fonts/Kanit-BoldItalic.ttf");
    for i in 0..OTHERS {
        // Shared, so that the lamps thin out with the car.
        let skin = ghosts.add(Ghost::default());
        commands.spawn((
            Car(i),
            Mesh3d(cars[0][0].clone()),
            MeshMaterial3d(skin.clone()),
            Transform::default(),
            Visibility::Hidden,
        )).with_children(|car| {
            for (lamp, side) in lamps.iter().zip([-1.0, 1.0]) {
                let (middle, apart) = garage::SIREN;
                car.spawn((
                    Lamp(i, side),
                    Mesh3d(lamp.clone()),
                    MeshMaterial3d(skin.clone()),
                    Transform::from_translation(middle + Vec3::X * side * apart)
                        .with_scale(Vec3::ZERO),
                    NotShadowCaster,
                ));
            }
            for which in 0..4 {
                car.spawn((
                    Wheel(i, which),
                    Mesh3d(wheels[0][0].1.clone()),
                    MeshMaterial3d(skin.clone()),
                    Transform::from_scale(Vec3::ZERO),
                ));
            }
            car.spawn((
                Wheel(i, GLOW),
                Mesh3d(wheels[0][0].1.clone()),
                MeshMaterial3d(skin.clone()),
                Transform::from_scale(Vec3::ZERO),
                NotShadowCaster,
            ));
        });
        // The trail thins out with the ball.
        let skin = ghosts.add(Ghost::default());
        commands.spawn((
            Ball(i),
            Mesh3d(balls[0].clone()),
            MeshMaterial3d(skin.clone()),
            Transform::default(),
            Visibility::Hidden,
        ));
        for n in 0..BITS {
            commands.spawn((
                Bit(i, n),
                Mesh3d(balls[0].clone()),
                MeshMaterial3d(skin.clone()),
                Transform::default(),
                Visibility::Hidden,
                NotShadowCaster,
            ));
        }
        commands.spawn((
            Tag(i),
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(4),
                ..default()
            },
            GlobalZIndex(-1),
            Visibility::Hidden,
            children![
                emotes::sign(i),
                (
                    Bubble(i),
                    Node {
                        padding: UiRect::axes(px(14), px(1)),
                        border_radius: BorderRadius::all(px(12)),
                        display: Display::None,
                        ..default()
                    },
                    BackgroundColor(ACCENT),
                    children![(
                        BubbleText(i),
                        Text::new(""),
                        TextFont { font: bold.clone().into(), font_size: FontSize::Px(26.0), ..default() },
                        TextColor(INK),
                        TextLayout::no_wrap(),
                    )],
                ),
                (
                    NameBox(i),
                    Node {
                        padding: UiRect::axes(px(8), px(0)),
                        border: UiRect::bottom(px(3)),
                        align_items: AlignItems::Center,
                        column_gap: px(8),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.14, 0.11, 0.23, 0.8)),
                    BorderColor::all(Color::WHITE),
                    children![(
                        TalkIcon(i),
                        Node { display: Display::None, ..default() },
                        children![crate::voice::icon(ACCENT)],
                    ), (
                        SolidSign(i),
                        Node { width: px(11), height: px(11), border: UiRect::all(px(2)), display: Display::None, ..default() },
                        BackgroundColor(Color::NONE),
                        BorderColor::all(ACCENT),
                    ), (
                        TagText(i),
                        Text::new(""),
                        TextFont { font: font.clone().into(), font_size: FontSize::Px(17.0), ..default() },
                        TextColor(Color::srgb(0.98, 0.92, 0.81)),
                        TextLayout::no_wrap(),
                    )],
                ),
            ],
        ));
    }
    commands.insert_resource(Models { cars, wheels, balls });
    commands.insert_resource(Haze(ghosts.add(Ghost { solid: Vec4::splat(0.5), ..default() })));
}

fn in_match(session: &Session) -> bool {
    session.status == Status::Playing
}

fn color_of(session: &Session, id: u8) -> usize {
    let players = session.room.iter().flat_map(|r| &r.players);
    let color = players.into_iter().find(|p| p.id == id).map_or(0, |p| p.color as usize);
    color.min(COLORS.len() - 1)
}

fn wear_of(session: &Session, settings: &Settings, id: u8) -> Wear {
    let Some(room) = &session.room else { return default() };
    if room.you == id {
        return settings.worn().wear;
    }
    room.players.iter().find(|p| p.id == id).map_or(default(), |p| p.wear)
}

/// In a match your car, ball, marker and trail take your own color. What was bought for
/// them shows everywhere.
fn paint_own(
    game: Res<Game>,
    session: Res<Session>,
    settings: Res<Settings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut look: ResMut<Look>,
    mut shown: Local<Option<(usize, bool, [Option<&'static str>; 2])>>,
    mut parts: Query<(
        &mut Mesh3d,
        Has<BallMesh>,
        Has<BallMarker>,
        Option<&TrailDot>,
    )>,
) {
    let mine = session.room.as_ref().filter(|_| in_match(&session));
    let paint = mine.map_or(COLORS.len(), |room| color_of(&session, room.you));
    let wear = settings.worn().wear;
    // Whose own car stands where follows from its color.
    let w = &game.world;
    let on: [(Wear, Plate); sim::PLAYERS] = std::array::from_fn(|slot| {
        let me = (wear, settings.plate);
        let Some(room) = mine else {
            return if slot == w.me as usize { me } else { default() };
        };
        let color = w.traffic.vehicles.get(w.own(slot) as usize).map_or(0, |v| v.color);
        let owner = room.players.iter().find(|p| p.color as u32 + 1 == color);
        owner.map_or(default(), |p| if p.id == room.you { me } else { (p.wear, p.plate) })
    });
    // Whatever somebody has written on theirs, a clip is for anybody to see.
    let shown_plate = |plate| if game.film.is_clip() { Plate::new("ZOOMER") } else { plate };
    let (wears, plates) = (on.map(|o| o.0), on.map(|o| shown_plate(o.1)));
    if (look.wears, look.plates) != (wears, plates) {
        (look.wears, look.plates) = (wears, plates);
    }
    // A ghost sees no other color than this one.
    let ghost = w.is_ghost();
    let on = [Shelf::Ball, Shelf::Trail].map(|s| wear.on(s).map(|i| i.key));
    if *shown == Some((paint, ghost, on)) {
        return;
    }
    *shown = Some((paint, ghost, on));
    look.paint = COLORS.get(paint).copied();
    look.ball = COLORS.get(paint).copied().unwrap_or(scene::PINK);
    let color = if ghost { scene::PINK } else { look.ball };
    let ball = meshes.add(trim::ball(color, true, wear));
    let marker = meshes.add(scene::arrow_mesh(color));
    let dots: Vec<_> = (0..trim::PIECES).map(|i| meshes.add(trim::piece(i, color, wear))).collect();
    for (mut mesh, is_ball, is_marker, is_dot) in &mut parts {
        let new = match (is_ball, is_marker, is_dot) {
            (true, ..) => &ball,
            (_, true, _) => &marker,
            (.., Some(dot)) => &dots[dot.0 % dots.len()],
            _ => continue,
        };
        mesh.0 = new.clone();
    }
}

/// Makes what the others have on, whenever that changes.
fn dress(
    game: Res<Game>,
    session: Res<Session>,
    settings: Res<Settings>,
    look: Res<Look>,
    time: Res<Time<Real>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut all: ResMut<Dressed>,
) {
    if !in_match(&session) {
        return;
    }
    let w = &game.world;
    for (r, it) in session.remotes.iter().zip(&mut all.0) {
        it.rest -= time.delta_secs();
        if it.rest > 0.0 {
            continue;
        }
        // Anybody's own car, whoever drives it now.
        let slot = r.ride.checked_sub(w.own(0)).and_then(|s| look.wears.get(s as usize));
        let car = slot
            .map(|wear| wear.of_car())
            .filter(|wear| *wear != Wear::default())
            .and_then(|wear| Some((r.kind, rides::paint_of(w, r.ride, r.kind)?, wear)));
        if it.car != car {
            it.car = car;
            it.rest = 1.0;
            if let Some((kind, paint, wear)) = car {
                it.body = meshes.add(trim::loaded(kind, paint, wear).build());
                it.glow = trim::underglow(kind, wear).map(|light| meshes.add(light.build()));
                let wheels = trim::turning(kind, wear).into_iter();
                it.wheels = wheels.map(|(home, wheel)| (home, meshes.add(wheel.build()))).collect();
            }
        }
        let (color, wear) = (color_of(&session, r.id), wear_of(&session, &settings, r.id));
        let ball = Some((color, wear.of_ball())).filter(|(_, wear)| *wear != Wear::default());
        if it.ball != ball {
            it.ball = ball;
            it.rest = 1.0;
            it.trail.clear();
            if ball.is_some() {
                it.marked = meshes.add(trim::ball(COLORS[color], false, wear));
                if wear.on(Shelf::Trail).is_some() {
                    it.trail = (0..trim::PIECES).map(|i| meshes.add(trim::piece(i, COLORS[color], wear))).collect();
                }
            }
        }
    }
}

impl Dressed {
    /// What a remote car has on, if it is one from the garage and still the same.
    fn car(&self, i: usize, world: &sim::World, r: &super::Remote) -> Option<&Dress> {
        let it = self.0.get(i)?;
        let (kind, paint, _) = it.car?;
        (kind == r.kind && rides::paint_of(world, r.ride, r.kind) == Some(paint)).then_some(it)
    }
}

pub fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn thin(ghosts: &mut Assets<Ghost>, material: &MeshMaterial3d<Ghost>, solid: f32) {
    if ghosts.get(&material.0).is_some_and(|g| (g.solid.x - solid).abs() > 0.004)
        && let Some(mut ghost) = ghosts.get_mut(&material.0)
    {
        ghost.solid.x = solid;
    }
}

fn cars(
    game: Res<Game>,
    session: Res<Session>,
    models: Res<Models>,
    dressed: Res<Dressed>,
    club: Res<crate::rough::crew::Club>,
    mut ghosts: ResMut<Assets<Ghost>>,
    camera: Single<&Transform, (With<Eye>, Without<Car>)>,
    mut cars: Query<
        (&Car, &mut Mesh3d, &MeshMaterial3d<Ghost>, &mut Transform, &mut Visibility),
        Without<Eye>,
    >,
    time: Res<Time>,
    mut falls: Local<[sim::Fall; sim::PLAYERS]>,
    mut yard: ResMut<wear::Yard>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut opened: Local<std::collections::HashMap<(sim::Kind, u32), Handle<Mesh>>>,
) {
    for (car, mut mesh, material, mut t, mut visible) in &mut cars {
        // On foot they are drawn elsewhere, and so is the car they left.
        let remote = session.remotes.get(car.0).filter(|r| in_match(&session) && r.foot.is_none());
        let Some(r) = remote else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        let road = game.world.road;
        // Nobody sends how deep they are: over the hole, that follows by itself.
        let mut fall = sim::Fall::default();
        if road != sim::Road::PuttPalace && (road != sim::Road::QuarryDrop || sim::over_hole(r.car.x, r.car.s)) && let Some(f) = falls.get_mut(car.0) {
            let there = game.world.traffic.hole && sim::over_hole(r.car.x, r.car.s);
            if !there {
                *f = fall;
            }
            let fits = r.kind.spec().half_length < sim::HOLE_HALF_SIZE;
            for _ in 0..(time.delta_secs() * sim::TICK_RATE as f32).round().min(60.0) as u32 {
                f.step(there && fits, sim::DT);
            }
            fall = *f;
        }
        let (y, tilt) = if road == sim::Road::PuttPalace {
            let steps = (time.delta_secs() * sim::TICK_RATE as f32).round().min(60.0) as u32;
            let mut mine = sim::Fall::default();
            crate::palace::theirs(falls.get_mut(car.0).unwrap_or(&mut mine), r.kind, r.car, r.yaw + r.drift, r.car_speed, steps)
        } else if road == sim::Road::QuarryDrop && !(game.world.traffic.hole && sim::over_hole(r.car.x, r.car.s)) {
            let steps = (time.delta_secs() * sim::TICK_RATE as f32).round().min(60.0) as u32;
            let mut mine = sim::Fall::default();
            crate::quarry::theirs(falls.get_mut(car.0).unwrap_or(&mut mine), (r.car.x, r.car.s), r.yaw + r.drift, r.car_speed, r.kind.spec().springy(), steps)
        } else {
            (fall.y, scene::dive(fall.y))
        };
        let place = at(road, r.car.x, y, r.car.s);
        // Measured from the nearest end, since a bus is long.
        let distance = camera.translation.distance(place) - r.kind.spec().half_length;
        // Whole on the grid, where nobody has to see past them yet.
        let grid = 1.0 - game.world.clock / 1.5;
        // What can be run into is there to be seen.
        let near = if r.solid || game.onlooker || game.spectates == Some(r.id) { 1.0 } else { smooth(2.0, 20.0, distance) };
        let solid = near.max(grid) * if r.crashed { 0.7 } else { 1.0 };
        visible.set_if_neq(if solid > 0.03 { Visibility::Inherited } else { Visibility::Hidden });
        thin(&mut ghosts, material, solid);
        // Out of the garage in their own color, or taken from the road as it was.
        let taken = game.world.traffic.vehicles.get(r.ride as usize).filter(|_| rides::from_the_road(r.kind));
        let taken = taken.and_then(|v| {
            if let Some(theirs) = club.taken(r.ride as usize, v.color) {
                return Some(theirs);
            }
            let style = rides::style(v.kind, v.color);
            Some(&*opened.entry((v.kind, style)).or_insert_with(|| meshes.add(rides::driven(v.kind, style).build())))
        });
        // Somebody else's own car keeps that player's color.
        let paint = rides::paint_of(&game.world, r.ride, r.kind);
        let color = COLORS.iter().position(|c| Some(*c) == paint).unwrap_or(color_of(&session, r.id));
        let own = r.kind.spot().and_then(|i| models.cars[color].get(i));
        let dressed = dressed.car(car.0, &game.world, r);
        let Some(want) = dressed.map(|d| &d.body).or(taken).or(own) else { continue };
        let tires = rides::from_the_road(r.kind);
        let want = if wear::looks(&r.damage, tires) == 0 {
            want.clone()
        } else if let Some((kind, paint, on)) = dressed.and_then(|d| d.car) {
            let what = (sim::Kind::Own(kind), color as u32, u32::MAX - 1, on);
            yard.get(&mut meshes, what, &r.damage, tires, || trim::loaded(kind, paint, on))
        } else {
            // Theirs, or whatever they took, but broken.
            let v = game.world.traffic.vehicles[r.ride as usize];
            let (kind, tint) = if tires { (v.kind, v.color) } else { (sim::Kind::Own(r.kind), color as u32) };
            let which = if tires && club.has(r.ride as usize) { r.ride } else { u32::MAX - 1 };
            yard.get(&mut meshes, (kind, tint, which, default()), &r.damage, tires, || match kind {
                sim::Kind::Own(_) if !tires => garage::loaded(r.kind, COLORS[color]),
                _ => crate::rough::crew::ride(&game.world, r.ride).unwrap_or_else(|| rides::driven(v.kind, v.color)),
            })
        };
        if mesh.0 != want {
            mesh.0 = want;
        }
        t.translation = place;
        t.rotation = lying(road, r.car.s, r.yaw + r.drift) * tilt * wear::sag(&r.damage);
        if r.kind.is_bike() {
            *t = *t * stance(r).place(r.kind);
        }
    }
}

/// How their bike stands. Its handlebars are part of the rest of it.
fn stance(r: &super::Remote) -> Stance {
    Stance { steered: 0.0, ..Stance::of(&r.sits_in()) }
}

/// Puts everyone's own character at the wheel of their car. On the grid they do the
/// same as our own driver.
fn drivers(
    mut commands: Commands,
    game: Res<Game>,
    session: Res<Session>,
    dressed: Res<Dressed>,
    mut meshes: ResMut<Assets<Mesh>>,
    cars: Query<(Entity, &Car, &MeshMaterial3d<Ghost>)>,
    (look, club, emotes, doors): (Res<Look>, Res<crate::rough::crew::Club>, Res<Emotes>, Res<crate::doors::swing::Doors>),
    mut drivers: Query<&mut seat::Driver>,
    mut shown: Local<[Option<(Entity, (CarKind, Rgb, Character, Plate, Wear))>; OTHERS]>,
) {
    let w = &game.world;
    for (car, &Car(i), skin) in &cars {
        let Some(r) = session.remotes.get(i).filter(|_| in_match(&session)) else { continue };
        let players = session.room.iter().flat_map(|room| &room.players);
        let Some(player) = players.into_iter().find(|p| p.id == r.id) else { continue };
        let mine = COLORS[color_of(&session, r.id)];
        let paint = rides::paint_of(w, r.ride, r.kind).unwrap_or(mine);
        // Their own plate stays on their own car.
        let own = !rides::from_the_road(r.kind) && paint == mine;
        let theirs = || if game.film.is_clip() { Plate::new("ZOOMER") } else { player.plate };
        let plate = if own { theirs() } else { look.plate(w, r.ride) };
        let wear = dressed.car(i, w, r).and_then(|d| d.car).map_or(default(), |c| c.2);
        let want = (r.kind, paint, player.driver, plate, wear);
        if let Some((driver, had)) = shown[i] {
            if had == want {
                if let Ok(mut driver) = drivers.get_mut(driver) {
                    driver.stance = stance(r);
                    (driver.act, driver.since) =
                        if w.clock > 0.0 { (seat::Act::Drive, w.clock) } else { seat::on_grid(w.time) };
                    if let Some(shown) = emotes.other(r.id) {
                        (driver.act, driver.since) = shown.act();
                    }
                    if let Some((side, open)) = doors.closing(r.ride) {
                        (driver.act, driver.since) = (seat::Act::Shut(side), open);
                    }
                }
                continue;
            }
            commands.entity(driver).despawn();
        }
        let driver =
            seat::spawn_driver(&mut commands, &mut meshes, &skin.0, (r.kind, paint), &player.driver, (plate, wear), car, 0);
        let v = w.traffic.vehicles.get(r.ride as usize);
        if v.is_some_and(|v| club.taken(r.ride as usize, v.color).is_some()) {
            commands.entity(driver).insert(Transform::from_xyz(0.0, -crate::rough::crew::LOWER, 0.0));
        }
        shown[i] = Some((driver, want));
    }
}

/// Wheels roll, and the front ones turn with each player's steering, also on the grid.
fn wheels(
    game: Res<Game>,
    dressed: Res<Dressed>,
    session: Res<Session>,
    models: Res<Models>,
    time: Res<Time>,
    mut wheels: Query<(&Wheel, &mut Mesh3d, &mut Transform)>,
    mut rolled: Local<[f32; OTHERS]>,
) {
    for (rolled, r) in rolled.iter_mut().zip(&session.remotes) {
        *rolled = (*rolled + r.car_speed * time.delta_secs()) % 1000.0;
    }
    for (wheel, mut mesh, mut t) in &mut wheels {
        let Some(r) = session.remotes.get(wheel.0) else { continue };
        // Some cars have their rear wheels built in.
        let dressed = dressed.car(wheel.0, &game.world, r);
        // The light under it lies on the road like the wheels.
        if wheel.1 == GLOW {
            let light = dressed.and_then(|d| d.glow.as_ref());
            t.scale = if light.is_some() { Vec3::ONE } else { Vec3::ZERO };
            t.rotation = wear::sag(&r.damage).inverse();
            t.translation = Vec3::ZERO;
            if r.kind.is_bike() {
                let upright = stance(r).place(r.kind).to_isometry().inverse();
                (t.translation, t.rotation) = (upright.translation.into(), upright.rotation * t.rotation);
            }
            if let Some(light) = light.filter(|light| mesh.0 != **light) {
                mesh.0 = light.clone();
            }
            continue;
        }
        let usual = r.kind.spot().and_then(|i| models.wheels.get(i));
        let wheels = dressed.map(|d| &d.wheels).or(usual);
        let Some((home, want)) = wheels.and_then(|w| w.get(wheel.1)) else {
            t.scale = Vec3::ZERO;
            continue;
        };
        let bike = r.kind.is_bike();
        let (down, size) = wear::flat(&r.damage, if bike { wheel.1 * 2 } else { wheel.1 }).unwrap_or((0.0, Vec3::ONE));
        t.scale = size;
        t.translation = *home - Vec3::Y * home.y * down;
        let steered = if wheel.1 < 2 && !bike { r.steered } else { 0.0 };
        t.rotation = Quat::from_rotation_y(-steered) * Quat::from_rotation_x(-rolled[wheel.0] / home.y);
        if mesh.0 != *want {
            mesh.0 = want.clone();
        }
    }
}

/// Two quick flashes on one side, then the other, like the player's own.
fn lamps(
    game: Res<Game>,
    settings: Res<Settings>,
    session: Res<Session>,
    mut lamps: Query<(&Lamp, &mut Transform)>,
) {
    let rate = if settings.effects.strength() < 1.0 { 0.6 } else { 1.4 };
    let beat = (game.world.time * rate).fract() * 2.0;
    for (lamp, mut t) in &mut lamps {
        let siren = session.remotes.get(lamp.0).is_some_and(|r| r.siren);
        let mine = (beat < 1.0) == (lamp.1 < 0.0);
        let on = siren && mine && !(0.4..0.55).contains(&beat.fract());
        let scale = Vec3::splat(f32::from(on));
        if t.scale != scale {
            t.scale = scale;
        }
    }
}

fn balls(
    game: Res<Game>,
    dressed: Res<Dressed>,
    session: Res<Session>,
    models: Res<Models>,
    mut ghosts: ResMut<Assets<Ghost>>,
    camera: Single<&Transform, (With<Eye>, Without<Ball>)>,
    mut balls: Query<
        (&Ball, &mut Mesh3d, &MeshMaterial3d<Ghost>, &mut Transform, &mut Visibility),
        Without<Eye>,
    >,
) {
    let road = game.world.road;
    let own = game.world.ball_shown();
    let own = at(road, own.x, own.y, own.s);
    for (ball, mut mesh, material, mut t, mut visible) in &mut balls {
        // Gone once its owner is done.
        let guest = game.world.guests.get(ball.0).filter(|_| in_match(&session));
        let Some(guest) = guest else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        let spot = guest.shown();
        let place = at(road, spot.x, spot.y, spot.s);
        // Fainter near your own ball, so yours is always the one that stands out.
        let solid = smooth(6.0, 40.0, camera.translation.distance(place))
            * (0.25 + 0.65 * smooth(3.0, 25.0, own.distance(place)));
        // On the small holes balls are always close, and one that is solid for us has to look like it.
        let solid = match game.world.putt {
            _ if game.onlooker => 1.0,
            Some(_) => if guest.hits { 1.0 } else { 0.4 },
            None if guest.hits => solid,
            None => solid * 0.6,
        };
        visible.set_if_neq(if solid > 0.03 { Visibility::Inherited } else { Visibility::Hidden });
        thin(&mut ghosts, material, solid);
        let color = color_of(&session, guest.id);
        let place_of = session.remotes.iter().position(|r| r.id == guest.id);
        let marked = place_of.and_then(|i| dressed.0.get(i)).filter(|d| d.ball.is_some_and(|b| b.0 == color));
        let want = marked.map_or(&models.balls[color], |d| &d.marked);
        if mesh.0 != *want {
            mesh.0 = want.clone();
        }
        // Rolls the way it moves.
        let moved = place - t.translation;
        let axis = Vec3::Y.cross(moved).normalize_or(Vec3::X);
        let turn = (moved.length() / sim::BALL_RADIUS * 0.3).min(1.0);
        t.rotation = (Quat::from_axis_angle(axis, turn) * t.rotation).normalize();
        t.translation = place;
    }
}

/// Behind the balls of those who bought a trail.
fn trails(
    dressed: Res<Dressed>,
    session: Res<Session>,
    game: Res<Game>,
    eye: Single<&Transform, (With<Eye>, Without<Bit>, Without<Ball>)>,
    balls: Query<(&Ball, &Transform, &Visibility), Without<Bit>>,
    mut bits: Query<(&Bit, &mut Mesh3d, &mut Transform, &mut Visibility)>,
    mut past: Local<[VecDeque<Vec3>; OTHERS]>,
    mut last: Local<f32>,
) {
    if dressed.0.iter().all(|d| d.trail.is_empty()) && past.iter().all(VecDeque::is_empty) {
        return;
    }
    let now = game.world.time;
    let step = !(0.0..0.045).contains(&(now - *last));
    if step {
        *last = now;
    }
    let whose = |i: usize| {
        let guest = game.world.guests.get(i).filter(|_| in_match(&session))?;
        let place = session.remotes.iter().position(|r| r.id == guest.id)?;
        dressed.0.get(place).filter(|d| !d.trail.is_empty())
    };
    for (ball, t, visible) in &balls {
        let past = &mut past[ball.0];
        if whose(ball.0).is_none() || *visible == Visibility::Hidden || past.front().is_some_and(|p| p.distance(t.translation) > if game.world.road == sim::Road::PuttPalace { 8.0 } else { 60.0 }) {
            past.clear();
        } else if step {
            past.push_front(t.translation);
            past.truncate(BITS + 1);
        }
    }
    for (&Bit(i, n), mut mesh, mut t, mut visible) in &mut bits {
        let past = &past[i];
        // Nothing behind a ball that lies still.
        let spot = past.get(n + 1).filter(|p| past[0].distance(**p) > 0.6 * (n + 1) as f32);
        let (Some(spot), Some(dress)) = (spot, whose(i)) else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        visible.set_if_neq(Visibility::Inherited);
        let want = &dress.trail[n % dress.trail.len()];
        if mesh.0 != *want {
            mesh.0 = want.clone();
        }
        let size = sim::BALL_RADIUS * 0.62 * (1.0 - n as f32 / BITS as f32);
        *t = trim::trail_place(*spot, past[n], size, eye.translation, true);
    }
}

fn tags(
    game: Res<Game>,
    session: Res<Session>,
    camera: Single<(&Camera, &Transform), With<Eye>>,
    mut tags: Query<(&Tag, &mut Node, &ComputedNode, &mut Visibility)>,
    mut plates: Query<(&NameBox, &mut BorderColor)>,
    (voice, emotes): (Res<Voice>, Res<Emotes>),
    mut icons: Query<(&TalkIcon, &mut Node), (Without<Tag>, Without<Bubble>)>,
    mut signs: Query<(&SolidSign, &mut Node, &mut BackgroundColor), (Without<Tag>, Without<Bubble>, Without<TalkIcon>)>,
    mut bubbles: Query<(&Bubble, &mut Node), Without<Tag>>,
    mut texts: Query<(&TagText, &mut Text)>,
    mut words: Query<(&BubbleText, &mut Text), Without<TagText>>,
) {
    let (camera, eye) = *camera;
    let view = GlobalTransform::from(*eye);
    for (tag, mut node, size, mut visible) in &mut tags {
        let phrase = session.remotes.get(tag.0).and_then(|r| {
            let last = session.chat.iter().rfind(|l| l.from == r.id && l.phrase)?;
            (last.at.elapsed().as_secs_f32() < BUBBLE).then_some(last)
        });
        let place = session.remotes.get(tag.0).filter(|_| in_match(&session)).and_then(|r| {
            let tall = if r.foot.is_some() { r.car.y + 1.9 } else { r.kind.spec().height };
            let top = at(game.world.road, r.car.x, tall + 0.7, r.car.s);
            // Not over cars beside or behind you, nor when too far to matter.
            let ahead = (top - eye.translation).dot(eye.forward().as_vec3());
            let spot = camera.world_to_viewport(&view, top).ok()?;
            let near = if phrase.is_some() || emotes.picture(r.id).is_some() {
                4.0
            } else if r.foot.is_some() || game.world.foot.is_some() {
                3.0
            } else {
                12.0
            };
            (near..500.0).contains(&ahead).then_some((r, spot))
        });
        // Nobody knows who that is.
        let hidden = game.world.chase.is_some_and(|c| !c.in_sight);
        let place = place.filter(|(r, _)| !(hidden && game.world.chase.is_some_and(|c| c.robber == r.id)));
        let Some((r, spot)) = place else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        visible.set_if_neq(Visibility::Inherited);
        let size = size.size() * size.inverse_scale_factor();
        node.left = px(spot.x - size.x / 2.0);
        node.top = px(spot.y - size.y);
        for (_, mut border) in plates.iter_mut().filter(|p| p.0.0 == tag.0) {
            border.set_if_neq(BorderColor::all(color(COLORS[color_of(&session, r.id)])));
        }
        for (_, mut node) in bubbles.iter_mut().filter(|b| b.0.0 == tag.0) {
            let display = if phrase.is_some() { Display::Flex } else { Display::None };
            if node.display != display {
                node.display = display;
            }
        }
        for (_, mut node) in icons.iter_mut().filter(|i| i.0.0 == tag.0) {
            let display = if voice.is_talking(r.id) && voice.gain(r.id) > 0.0 { Display::Flex } else { Display::None };
            if node.display != display {
                node.display = display;
            }
        }
        let contact = session.room.as_ref().is_some_and(|r| r.setup.contact) && r.foot.is_none();
        for (_, mut node, mut fill) in signs.iter_mut().filter(|s| s.0.0 == tag.0) {
            let display = if contact { Display::Flex } else { Display::None };
            if node.display != display {
                node.display = display;
            }
            fill.set_if_neq(BackgroundColor(if r.solid { ACCENT } else { Color::NONE }));
        }
        if let Some(line) = phrase {
            for (_, mut text) in words.iter_mut().filter(|t| t.0.0 == tag.0) {
                if text.0 != line.text {
                    text.0.clone_from(&line.text);
                }
            }
        }
        let players = session.room.iter().flat_map(|room| &room.players);
        let name = players.into_iter().find(|p| p.id == r.id).map_or(String::new(), |p| if p.bot { format!("{}  BOT", p.name) } else { p.name.clone() });
        for (_, mut text) in texts.iter_mut().filter(|t| t.0.0 == tag.0) {
            if text.0 != name {
                text.0.clone_from(&name);
            }
        }
    }
}
