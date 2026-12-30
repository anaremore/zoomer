//! The car and its driver on a turntable that the menus show next to its name.

use std::f32::consts::{PI, TAU};

use bevy::{
    asset::RenderAssetUsages,
    camera::{RenderTarget, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    mesh::VertexAttributeValues,
    light::NotShadowCaster,
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, save_to_disk},
    },
};
use sim::{CarKind, HOLE_HALF_SIZE};

use crate::{
    art::{Ink, Rgb, Shape, linear},
    epic::{self, balls, blasts::Stage, doll::{self, Cast, Puppet}, entrance, puffs, shows, smoke},
    feats, garage,
    people::{Character, seat},
    scene::{DARK, PINK},
    settings::{Screen, Settings},
    shade,
    shop::{ITEMS, Shelf, Wear},
    trim,
    tread::{self, Topic},
    tuning,
};

pub const LAYER: usize = 1;
/// Size in the menus. The picture is twice as fine.
pub const SIZE: (f32, f32) = (560.0, 190.0);

/// The same in the shop, where there is room for a larger one.
pub const SHOP_SIZE: (f32, f32) = (570.0, 380.0);

/// What the menus put on screen: the car, and what is tried on in the shop.
#[derive(Resource)]
pub struct Preview(pub Handle<Image>, pub Handle<Image>);

#[derive(Component)]
struct Turntable;

/// The camera for the shop, or the one for every other page.
#[derive(Component)]
struct Booth {
    shop: bool,
}

/// A doll that goes through everything a drive can do to it.
#[derive(Component)]
struct Rehearsing;

/// The car on the turntable, for what makes it move there.
#[derive(Component)]
struct Parked;

/// The ball on the turntable.
#[derive(Component)]
struct Rolling;

pub fn plugin(app: &mut App) {
    let mut images = app.world_mut().resource_mut::<Assets<Image>>();
    let [car, shop] = [SIZE, SHOP_SIZE].map(|(w, h)| {
        images.add(Image::new_target_texture(w as u32 * 2, h as u32 * 2, TextureFormat::Rgba8UnormSrgb, None))
    });
    app.insert_resource(Preview(car, shop))
        .init_resource::<OnTable>()
        .add_systems(Startup, setup)
        .add_systems(Update, (show, perform).chain().before(puffs::Drawn))
        .add_systems(PostUpdate, keep_paint);
}

fn setup(mut commands: Commands, preview: Res<Preview>) {
    for (image, shop) in [(&preview.0, false), (&preview.1, true)] {
        let mut it = commands.spawn((
            Booth { shop },
            Camera3d::default(),
            Camera {
                order: if shop { -3 } else { -1 },
                is_active: false,
                clear_color: ClearColorConfig::Custom(Color::srgb(0.95, 0.66, 0.40)),
                ..default()
            },
            RenderTarget::Image(image.clone().into()),
            Tonemapping::None,
            DebandDither::Disabled,
            RenderLayers::layer(LAYER),
            Projection::Perspective(PerspectiveProjection { fov: 0.36, ..default() }),
            Transform::default(),
        ));
        if shop {
            it.insert(puffs::ShopEye);
        }
    }
}

/// What is on the turntable.
#[derive(Clone, Copy, PartialEq)]
struct Shown {
    car: CarKind,
    locked: bool,
    who: Character,
    plate: crate::plate::Plate,
    wear: Wear,
    /// `None` outside the shop.
    shelf: Option<Shelf>,
    /// On the page about tuning, and what that is about.
    tunes: Option<Topic>,
    /// For a figure of somebody.
    cast: Cast,
}

/// What is there now, for `perform`. Nothing on every other page.
#[derive(Resource, Default)]
struct OnTable(Option<Shown>);

/// The color of the lines on the page about tuning, as everything to look at in the menus.
const AMBER: u32 = 0xF6B72E;

/// The circle that a ball with a trail rolls around.
const RING: f32 = 3.0;

fn show(
    mut commands: Commands,
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    menu: Res<crate::menu::Menu>,
    screen: Res<State<Screen>>,
    (mut meshes, mut shapes): (ResMut<Assets<Mesh>>, ResMut<shows::Shapes>),
    mut inks: ResMut<Assets<Ink>>,
    groove: Res<epic::Groove>,
    mut dolls: Query<&mut Puppet, With<Rehearsing>>,
    mut booths: Query<(&mut Camera, &mut Transform, &Booth)>,
    mut table: Query<(Entity, &mut Transform, &mut Visibility), (With<Turntable>, Without<Booth>)>,
    mut balls: Query<&mut Transform, (With<Rolling>, Without<Booth>, Without<Turntable>)>,
    (mut shown, mut on_table): (Local<Option<Shown>>, ResMut<OnTable>),
    (kids, bodies, mouse, mut stale): (Query<&Children>, Query<&Mesh3d>, Res<ButtonInput<MouseButton>>, Local<f32>),
) {
    let tunes = menu.tunes(&settings);
    let shelf = match screen.get() {
        _ if tunes.is_some() => None,
        Screen::Setup | Screen::Lobby if menu.shows.car => None,
        // The driver has a stage of their own.
        now if menu.shops(*now) && !menu.shelf().on_driver() => Some(menu.shelf()),
        _ => {
            for (mut camera, ..) in booths.iter_mut().filter(|(c, ..)| c.is_active) {
                camera.is_active = false;
            }
            // It stands where the road begins, and would throw its shadow there.
            for (.., mut seen) in &mut table {
                seen.set_if_neq(Visibility::Hidden);
            }
            on_table.0 = None;
            return;
        }
    };
    // The one of the page before this one, or it would go on.
    for (mut camera, ..) in booths.iter_mut().filter(|(c, _, b)| c.is_active && b.shop != (shelf.is_some() || tunes.is_some())) {
        camera.is_active = false;
    }
    let Some((mut camera, mut eye, _)) = booths.iter_mut().find(|(.., b)| b.shop == (shelf.is_some() || tunes.is_some())) else { return };
    if !camera.is_active {
        camera.is_active = true;
    }
    let (car, locked) = menu.car(&settings);
    let mut outfit = menu.dressed(&settings);
    // These shelves are never seen empty.
    if let Some(shelf @ (Shelf::Blast | Shelf::Buddy | Shelf::Bobble | Shelf::Smoke | Shelf::Entrance | Shelf::Sound)) = shelf
        && outfit.wear.on(shelf).is_none()
        && let Some(first) = ITEMS.iter().find(|i| i.shelf() == shelf)
    {
        outfit.put_on(first);
    }
    // A horn changes nothing to look at.
    let shelf = shelf.map(|s| if s == Shelf::Horn { Shelf::Paint } else { s });
    let now = Shown { car, locked, who: outfit.driver, plate: settings.plate, wear: outfit.wear.silent(), shelf, tunes, cast: default() };
    let now = match shelf {
        _ if (shelf.is_some() || tunes.is_some()) && outfit.wear.bobble().is_some() => Shown { cast: Cast { me: outfit.driver, rival: settings.rival, cuts: feats::cuts(&settings), ..default() }, ..now },
        _ => now,
    };
    let ball = matches!(shelf, Some(Shelf::Ball | Shelf::Trail));
    on_table.0 = Some(now);
    // Shades inside, finish and stripes are worked out from the paint, so they follow once a color stays.
    let waits = *stale > 0.0;
    if waits && !mouse.pressed(MouseButton::Left) {
        *stale -= time.delta_secs();
    }
    let rested = waits && *stale <= 0.0;
    // A car takes far too long to build to do that for every color on the way.
    if let Some(old) = *shown
        && old != now
        && let Some((from, to)) = old.wear.mixed().zip(now.wear.mixed())
        && (Shown { wear: { let mut wear = old.wear; wear.keep(to); wear }, ..old }) == now
        && table.iter().next().is_some_and(|(root, ..)| repaint(kids.iter_descendants(root).filter_map(|e| bodies.get(e).ok()), &mut meshes, from, to))
    {
        *shown = Some(now);
        *stale = 0.6;
    }
    if *shown != Some(now) || rested && *stale <= 0.0 {
        *stale = 0.0;
        // The next thing on a shelf is seen from where the last one was.
        let same_place = shown.is_some_and(|s| s.shelf == shelf && s.tunes == tunes);
        let turned = table.iter().next().filter(|_| same_place).map(|(_, t, _)| t.rotation);
        *shown = Some(now);
        for (old, ..) in &table {
            commands.entity(old).despawn();
        }
        let ink = inks.add(Ink::default());
        let layer = RenderLayers::layer(LAYER);
        let start = Quat::from_rotation_y(if ball { 0.0 } else { 2.5 });
        let mut root = commands.spawn((
            Turntable,
            Transform::from_rotation(turned.unwrap_or(start)),
            Visibility::default(),
            layer.clone(),
        ));
        if ball {
            let alone = shelf == Some(Shelf::Ball);
            root.with_children(|root| {
                let size = if alone { 1.0 } else { 0.62 };
                root.spawn((
                    Rolling,
                    Mesh3d(meshes.add(trim::ball(PINK, true, now.wear))),
                    MeshMaterial3d(ink.clone()),
                    Transform::from_xyz(if alone { 0.0 } else { RING }, 0.0, 0.0).with_scale(Vec3::splat(size)),
                    layer.clone(),
                ));
                for i in (0..14).filter(|_| !alone) {
                    let angle = -0.34 - i as f32 * 0.27;
                    let fade = 1.0 - i as f32 / 16.0;
                    let scale = sim::BALL_RADIUS * 0.6 * fade;
                    root.spawn((
                        Mesh3d(meshes.add(trim::piece(i, PINK, now.wear))),
                        MeshMaterial3d(ink.clone()),
                        Transform::from_translation(Quat::from_rotation_y(angle) * Vec3::X * RING)
                            .with_rotation(Quat::from_rotation_y(angle))
                            .with_scale(Vec3::splat(scale)),
                        layer.clone(),
                    ));
                }
            });
            let lit = alone && now.wear.has("ball_disco");
            if lit {
                // A room for its spots.
                let mut room = Shape::new();
                room.lathe(Vec3::ZERO, &[(6.2, 5.0), (6.2, -1.9), (5.6, -2.3), (0.0, -2.3)], 48, |i| [0x5B4F75, 0x6A5D86, 0x4F4569][i.min(2)]);
                commands.spawn((
                    Turntable, Mesh3d(meshes.add(room.build())), MeshMaterial3d(ink.clone()), Transform::default(), layer.clone(),
                ));
            }
            let away = match alone {
                // With room for a tail, or for the light.
                true if lit => 15.0,
                true if now.wear.has("ball_comet") => 13.0,
                true => sim::BALL_RADIUS * 8.5,
                false => 19.0,
            };
            *eye = Transform::from_xyz(0.0, away * if alone { 0.12 } else { 0.42 }, away).looking_at(Vec3::ZERO, Vec3::Y);
            return;
        }
        let root = root.id();
        if let Some(blast) = now.wear.blast().filter(|_| shelf == Some(Shelf::Blast)) {
            let mut green = Shape::new();
            let (r, edge) = (HOLE_HALF_SIZE, 15.0);
            green.lathe(Vec3::ZERO, &[(edge - 0.6, -1.2), (edge, 0.0), (r + 0.5, 0.0), (r, -0.12), (r, -4.0), (0.0, -4.0)], 48, |i| {
                [0x5B4F75, 0x86CC83, 0xF6EBD9, 0x4A3B5C, 0x2A2238][i.min(4)]
            });
            commands.entity(root).insert((Mesh3d(meshes.add(green.build())), MeshMaterial3d(ink.clone()), Transform::default()));
            let what = (blast, Stage::Hole, shows::Owner::Shop);
            let show = shows::spawn(&mut commands, &mut meshes, &mut shapes, &ink, what, PINK, Transform::default(), LAYER);
            commands.entity(show).insert(Turntable);
            *eye = Transform::from_xyz(0.0, 9.5, 57.0).looking_at(Vec3::Y * 7.0, Vec3::Y);
            return;
        }
        if let Some(bobble) = now.wear.bobble().filter(|_| shelf == Some(Shelf::Bobble)) {
            let mut dash = Shape::new();
            dash.lathe(Vec3::ZERO, &[(0.0, -0.05), (0.150, -0.05), (0.165, -0.035), (0.165, -0.012), (0.150, 0.0), (0.0, 0.0)], 40, |i| {
                [0x3A3048, 0x3A3048, 0x5B4F75, 0x5B4F75, 0x6A5D86][i.min(4)]
            });
            commands.entity(root).insert((Mesh3d(meshes.add(dash.build())), MeshMaterial3d(ink.clone())));
            let doll = doll::spawn(&mut commands, &mut meshes, &ink, bobble, &now.cast, false, LAYER);
            commands.entity(doll).insert((Rehearsing, ChildOf(root)));
            *eye = Transform::from_xyz(0.0, 0.17, 0.92).looking_at(Vec3::Y * 0.088, Vec3::Y);
            return;
        }
        if tunes == Some(Topic::Tires) {
            let tire = tread::draw(tuning::tires(car, now.wear));
            commands.entity(root).insert((Mesh3d(meshes.add(tire.build())), MeshMaterial3d(ink.clone()), NotShadowCaster));
            *eye = tread::eye();
            return;
        }
        let spec = car.spec();
        let mut floor = Shape::new();
        let r = spec.half_length + 0.9;
        // Deep enough for something to come out of it.
        let deep = if shelf == Some(Shelf::Entrance) { 4.0 } else { 0.12 };
        floor.column(Vec3::Y * -deep, deep, (r + 0.1, r), 40, 0x5B4F75);
        commands.entity(root).insert((Mesh3d(meshes.add(floor.build())), MeshMaterial3d(ink.clone())));
        let colors = (car, garage::paint(car));
        let ink_too = ink.clone();
        let body = if locked {
            let mut dark = garage::with_front_wheels(car, garage::paint(car));
            dark.add(&shade::shape(sim::Kind::Own(car)), Transform::IDENTITY);
            dark.silhouette(DARK);
            let place = (Transform::default(), layer);
            commands.spawn((Mesh3d(meshes.add(dark.build())), MeshMaterial3d(ink), place)).id()
        } else {
            let (body, driver) = seat::spawn_car(
                &mut commands,
                &mut meshes,
                &ink,
                colors,
                &now.who,
                (settings.plate, now.wear),
                LAYER,
            );
            commands.entity(driver).insert(seat::ShowOff);
            body
        };
        commands.entity(root).add_child(body);
        commands.entity(body).insert(Parked);
        // Everything that is on shows at once.
        let low = tuning::down(tuning::Sits::of(car, now.wear).drop);
        if let Some(bobble) = now.wear.bobble().filter(|_| (shelf.is_some() || tunes.is_some()) && !locked) {
            let doll = doll::spawn(&mut commands, &mut meshes, &ink_too, bobble, &Cast { rides: Some(car), ..now.cast }, false, LAYER);
            commands.entity(doll).insert((Rehearsing, low * epic::dash(car), ChildOf(root)));
        }
        let at = epic::stand(car);
        if let Some(buddy) = now.wear.buddy().filter(|_| (shelf.is_some() || tunes.is_some()) && !locked) {
            let doll = doll::spawn(&mut commands, &mut meshes, &ink_too, buddy, &Cast::default(), false, LAYER);
            commands.entity(doll).insert((Rehearsing, low * Transform::from_translation(at), ChildOf(root)));
        }
        if let Some(topic) = tunes {
            let leans = topic == Topic::Camber;
            *eye = tuning_eye(car, leans);
            if let Some(mark) = Mark::of(car, now.wear, leans) {
                let look = (Mesh3d(meshes.add(mark.draw(&eye))), MeshMaterial3d(ink_too), RenderLayers::layer(LAYER));
                commands.spawn((Turntable, NotShadowCaster, Transform::default(), look));
            }
            return;
        }
        if shelf == Some(Shelf::Buddy) {
            let middle = Vec3::Y * (at.y + 0.12);
            *eye = Transform::from_translation(middle + Vec3::new(0.0, 1.5, 7.4)).looking_at(middle, Vec3::Y);
            return;
        }
        if shelf == Some(Shelf::Plate) {
            // Right behind it.
            let at = crate::plate::place(car);
            *eye = Transform::from_translation(at + Vec3::new(0.0, 0.55, 3.6)).looking_at(at + Vec3::Y * 0.05, Vec3::Y);
            return;
        }
        // Far enough back to fit it whichever way it is turned.
        let wide = match shelf {
            // Room for a helicopter.
            Some(Shelf::Entrance) => 7.2,
            Some(Shelf::Smoke) => 4.9,
            Some(Shelf::Bikes) => 2.75,
            Some(_) => 3.6,
            None => 2.75,
        };
        let away = f32::max(r * wide, spec.height * if shelf.is_some() { 4.2 } else { 6.0 });
        let middle = Vec3::Y * (spec.height * 0.45 + if shelf == Some(Shelf::Entrance) { 2.9 } else { 0.0 });
        *eye = Transform::from_translation(middle + Vec3::new(0.0, away * 0.28, away)).looking_at(middle, Vec3::Y);
    }
    let sway = (time.elapsed_secs() * 0.7).sin();
    for (_, mut t, mut seen) in &mut table {
        seen.set_if_neq(Visibility::Inherited);
        match shelf {
            // Still, to see what each step does.
            None if tunes.is_some() => t.rotation = Quat::IDENTITY,
            // These are only on one side of the car, or best seen from there.
            Some(Shelf::Plate) => t.rotation = Quat::from_rotation_y(sway * 0.12),
            Some(Shelf::Blast) => {}
            Some(Shelf::Buddy) => t.rotation = Quat::from_rotation_y(PI + 0.25 + sway * 0.7),
            Some(Shelf::Bobble) => t.rotation = Quat::from_rotation_y(PI + sway * 0.55),
            Some(Shelf::Sound) => t.rotation = Quat::from_rotation_y(sway * 0.7),
            Some(Shelf::Wheels) => t.rotation = Quat::from_rotation_y(1.57 + sway * 0.6),
            // So that a face on it is never turned away for long.
            Some(Shelf::Ball) => t.rotation = Quat::from_rotation_y(sway * 0.9) * Quat::from_rotation_x(sway * 0.25),
            Some(Shelf::Entrance) => t.rotation = Quat::from_rotation_y(2.5 + sway * 0.25),
            Some(Shelf::Smoke) => t.rotate_y(time.delta_secs() * SPIN),
            _ => t.rotate_y(time.delta_secs() * 0.6),
        }
    }
    for mut doll in &mut dolls {
        doll.feel = epic::rehearsal(time.elapsed_secs(), groove.beat, shelf == Some(Shelf::Bobble));
    }
    for mut t in &mut balls {
        if shelf == Some(Shelf::Trail) {
            t.rotation = (Quat::from_rotation_x(-time.delta_secs() * 0.9) * t.rotation).normalize();
        }
    }
}

/// Gives whatever is in this paint another. False if there is nothing to be changed.
fn repaint<'a>(all: impl Iterator<Item = &'a Mesh3d>, meshes: &mut Assets<Mesh>, from: Rgb, to: Rgb) -> bool {
    let [from, to] = [from, to].map(|c| linear(trim::plain(c), 0.0));
    let mut any = false;
    for body in all {
        let has = |m: &Mesh| match m.try_attribute(Mesh::ATTRIBUTE_COLOR) {
            Ok(VertexAttributeValues::Float32x4(colors)) => colors.iter().any(|c| c[..3] == from[..3]),
            _ => false,
        };
        if !meshes.get(body).is_some_and(has) {
            continue;
        }
        if let Some(mut mesh) = meshes.get_mut(body)
            && let Ok(VertexAttributeValues::Float32x4(colors)) = mesh.try_attribute_mut(Mesh::ATTRIBUTE_COLOR)
        {
            colors.iter_mut().filter(|c| c[..3] == from[..3]).for_each(|c| *c = [to[0], to[1], to[2], c[3]]);
            any = true;
        }
    }
    any
}

/// The car on the turntable of the shop can be repainted, so its shape is not given away to the graphics card.
fn keep_paint(menu: Res<crate::menu::Menu>, new: Query<(Entity, &Mesh3d), Added<Mesh3d>>, above: Query<&ChildOf>, table: Query<(), With<Turntable>>, mut meshes: ResMut<Assets<Mesh>>) {
    if menu.shelf() != Shelf::Paint {
        return;
    }
    for (it, body) in &new {
        if above.iter_ancestors(it).any(|e| table.contains(e))
            // Drivers are shared, and gone already.
            && meshes.get(body).is_some_and(|m| m.try_attribute(Mesh::ATTRIBUTE_COLOR).is_ok())
            && let Some(mut mesh) = meshes.get_mut(body)
        {
            mesh.asset_usage = RenderAssetUsages::all();
        }
    }
}

/// Half of what the camera sees, up and to the right, one step ahead of it.
pub const HALF: f32 = 0.181_968;

/// Where the page about tuning looks at a car from: at its side, or at one of its front wheels.
fn tuning_eye(car: CarKind, leans: bool) -> Transform {
    let spec = car.spec();
    let wide = HALF * SHOP_SIZE.0 / SHOP_SIZE.1;
    if !leans || car.is_bike() {
        let away = f32::max((spec.half_length + 0.35) / wide, spec.height * 0.72 / HALF) + spec.half_width;
        let middle = Vec3::Y * spec.height * 0.5;
        return Transform::from_translation(middle + Vec3::new(away, away * 0.05, 0.0)).looking_at(middle, Vec3::Y);
    }
    let [(x, z, radius, _), _] = garage::axles(car);
    let middle = Vec3::new(x * 0.62, radius * 1.35, -z.abs());
    let away = radius * 2.7 / HALF;
    Transform::from_translation(middle + Vec3::new(0.62, 0.16, -0.78) * away).looking_at(middle, Vec3::Y)
}

/// Lines in that picture that show what has changed, and where the words about them go.
pub struct Mark {
    /// Where the car was, in pieces, and how it is now.
    was: (Vec3, Vec3),
    now: Option<(Vec3, Vec3)>,
    words: Vec3,
}

impl Mark {
    /// None as long as everything is as it came from the factory.
    pub fn of(car: CarKind, wear: Wear, leans: bool) -> Option<Self> {
        let sits = tuning::Sits::of(car, wear);
        let spec = car.spec();
        if !leans {
            // Without a roof it is the fin, or the basket.
            let (high, back) = match car {
                CarKind::Albatross => (spec.height, 0.95),
                CarKind::Bogetta => (1.20, 0.95),
                _ => (spec.height, 0.5),
            };
            let end = Vec3::new(0.0, high, -spec.half_length * 0.5);
            return (sits.drop != 0.0).then_some(Self { was: (end.with_z(spec.half_length * back), end), now: None, words: end });
        }
        let [(x, z, radius, width), _] = garage::axles(car);
        let (x, radius, width) = tuning::raise(car, wear).map_or((x, radius, width), |r| (r.apart, r.radius, r.width));
        let lean = sits.lean[0];
        let wheel = sits.wheel(Vec3::new(x, radius, -z.abs()), false, 0.0);
        // On the outer side of the tire, from the road to a little over it.
        let foot = wheel * Vec3::new(width / 2.0, -radius, 0.0);
        let long = radius * 2.3;
        let top = foot + Vec3::Y * long;
        (lean > 0.0).then(|| Self { was: (foot, top), now: Some((foot, foot + wheel.rotation * Vec3::Y * long)), words: top })
    }

    /// Where the words begin or end, as shares of the picture from its upper left corner.
    pub fn at(&self, car: CarKind, leans: bool) -> Vec2 {
        let p = tuning_eye(car, leans).compute_affine().inverse().transform_point3(self.words);
        let ahead = -p.z * HALF;
        Vec2::new(0.5 + p.x / ahead * SHOP_SIZE.1 / SHOP_SIZE.0 / 2.0, 0.5 - p.y / ahead / 2.0)
    }

    /// Close to the eye, so that nothing is in front of them.
    fn draw(&self, eye: &Transform) -> Mesh {
        const DASHES: usize = 9;
        let mut lines = Shape::new();
        lines.glowing();
        // With a dark edge, to be seen on every paint: that is a thicker line behind it.
        for (close, wide, color) in [(0.21, 0.0032, 0x2A2238), (0.2, 0.0016, AMBER)] {
            let near = |p: Vec3| eye.translation + (p - eye.translation) * close;
            let thick = |p: Vec3| p.distance(eye.translation) * close * wide;
            let (from, to) = self.was;
            // The edge goes around the ends as well.
            let more = (to - from).normalize() * from.distance(eye.translation) * (wide - 0.0016);
            for i in 0..DASHES {
                let at = |part: f32, more: Vec3| near(from.lerp(to, (i as f32 + part) / (DASHES as f32 - 0.4)) + more);
                lines.bar(at(0.0, -more), at(0.6, more), thick(from), 6, color);
            }
            if let Some((from, to)) = self.now {
                lines.bar(near(from - more), near(to + more), thick(from) * 1.2, 6, color);
            }
        }
        lines.build()
    }
}

/// How fast a car goes round that makes smoke, in radians a second.
const SPIN: f32 = 1.5;

/// What `perform` has on the stage besides the car or the ball.
#[derive(Default)]
struct Act {
    of: Option<Shown>,
    ink: Handle<Ink>,
    dragon: Vec<Entity>,
    entrance: Option<entrance::Set>,
    hulls: Vec<Entity>,
    light: Option<Entity>,
    t: f32,
    due: f32,
}

/// Lets things happen on the stage that only happen on the road: smoke, arrivals, and balls
/// that burn or shine.
fn perform(
    mut commands: Commands,
    (time, settings, table): (Res<Time<Real>>, Res<Settings>, Res<OnTable>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut inks: ResMut<Assets<Ink>>,
    mut puffs: ResMut<puffs::Puffs>,
    mut eggs: ResMut<smoke::Hatchery>,
    turntable: Query<&Transform, (With<Turntable>, With<Children>)>,
    mut car: Query<&mut Transform, (With<Parked>, Without<Turntable>)>,
    mut under: Query<&mut Transform, (With<shade::OnStage>, Without<Parked>, Without<Turntable>)>,
    mut balls: Query<&mut Transform, (With<Rolling>, Without<Turntable>, Without<Parked>, Without<shade::OnStage>)>,
    mut places: Query<(&mut Transform, &mut Visibility), (Without<Turntable>, Without<Parked>, Without<Rolling>, Without<shade::OnStage>)>,
    mut act: Local<Act>,
) {
    let act = &mut *act;
    if act.of != table.0 {
        for old in act.dragon.drain(..).chain(act.hulls.drain(..)).chain(act.light.take()) {
            commands.entity(old).despawn();
        }
        if let Some(set) = act.entrance.take() {
            set.strike(&mut commands);
        }
        puffs.clear_shop();
        let same = act.of.zip(table.0).is_some_and(|(a, b)| a.shelf == b.shelf && a.wear == b.wear);
        (act.of, act.due) = (table.0, 0.0);
        act.t = if same { act.t } else { 0.0 };
        let Some(now) = act.of else { return };
        if act.ink == Handle::default() {
            act.ink = inks.add(Ink::default());
        }
        match now.shelf {
            Some(Shelf::Smoke) if now.wear.smoke().is_some_and(|s| s.dragon) => {
                act.dragon = smoke::hatch(&mut commands, &mut meshes, &mut eggs, &act.ink, LAYER);
            }
            Some(Shelf::Entrance) => {
                let what = now.wear.entrance().map(|e| (*e, now.car, 0, PINK));
                act.entrance = what.map(|what| entrance::Set::build(&mut commands, &mut meshes, &act.ink, what, LAYER));
            }
            Some(Shelf::Ball) => {
                let disco = now.wear.has("ball_disco");
                if now.wear.has("ball_comet") {
                    act.hulls = balls::kindle(&mut commands, &mut meshes, &act.ink, PINK, LAYER);
                }
                if disco {
                    let light = (balls::light(true, PINK, 0.75, 9.0), Transform::default(), RenderLayers::layer(LAYER));
                    act.light = Some(commands.spawn(light).id());
                }
            }
            _ => {}
        }
        return;
    }
    let Some(now) = act.of else { return };
    let dt = time.delta_secs().min(0.05);
    act.t += dt;
    let t = act.t;
    let calm = settings.effects.strength();
    let base = turntable.iter().next().copied().unwrap_or_default();
    let spec = now.car.spec();
    if let Some(it) = now.wear.smoke().filter(|_| now.shelf == Some(Shelf::Smoke) && !now.locked) {
        act.due = (act.due + dt * 20.0).min(3.0);
        let color = it.tint(trim::paint(now.wear, garage::paint(now.car)));
        while act.due >= 1.0 {
            act.due -= 1.0;
            for side in [-1.0, 1.0] {
                let wheel = base * Vec3::new(side * (spec.half_width - 0.1), 0.0, spec.half_length * 0.66);
                // The way that its tail goes.
                smoke::puff(&mut puffs, wheel, Vec3::Y.cross(wheel) * SPIN * -1.2, 0.7, Some(color), true);
            }
        }
        let turn = base.rotation.to_euler(EulerRot::YXZ).0;
        let grown = epic::smooth(0.4, 2.8, t);
        let path = smoke::round(turn, spec.half_length + 0.55, t);
        let open = (epic::smooth(3.0, 3.3, t) * (t * 1.6).sin()).max(0.0);
        for (n, part) in act.dragon.iter().enumerate() {
            if let Ok((mut place, mut visible)) = places.get_mut(*part) {
                *place = smoke::coil(n, &path, grown, open);
                visible.set_if_neq(Visibility::Inherited);
            }
        }
    }
    if let Some((set, it)) = act.entrance.as_ref().zip(now.wear.entrance()) {
        let t = t % (entrance::OVER + 1.6);
        set.show(&mut places, base, t);
        it.air(&mut puffs, base, t, dt * (0.4 + 0.6 * calm), now.car, true);
        let low = tuning::down(tuning::Sits::of(now.car, now.wear).drop);
        for mut car in &mut car {
            *car = it.car(t, 0, spec.height) * low;
            under.iter_mut().for_each(|mut at| *at = shade::on_stage(&car));
        }
    }
    for (which, hull) in act.hulls.iter().enumerate() {
        // It flies past, faster and slower.
        let long = 3.2 + 1.1 * (t * 1.1).sin();
        if let Ok((mut place, _)) = places.get_mut(*hull) {
            *place = balls::around(which, Vec3::new(-0.88, -0.22, 0.42).normalize(), long, t);
        }
    }
    if let Some((mut place, _)) = act.light.and_then(|l| places.get_mut(l).ok()) {
        place.translation = Vec3::Y * 0.4;
        for mut ball in &mut balls {
            ball.rotation = balls::slowly(t % (TAU * 100.0));
        }
    }
}

/// `--showroom FILE [--car N] [--wear "KEY KEY"]`: a picture of every car, or of one, from the front, the
/// side and the back. Then the game closes.
/// With `--hurt engine=90,front-left=80` they are broken like that.
pub struct Showroom(pub String, pub Option<CarKind>, pub Wear, pub sim::Damage);

const SHOW_LAYER: usize = 5;

impl Plugin for Showroom {
    fn build(&self, app: &mut App) {
        let (file, only, wear, hurt) = (self.0.clone(), self.1, self.2, self.3);
        let image = Image::new_target_texture(2100, if only.is_some() { 700 } else { 2450 }, TextureFormat::Rgba8UnormSrgb, None);
        let image = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        let target = image.clone();
        let park = move |mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut inks: ResMut<Assets<Ink>>| {
            let ink = inks.add(Ink::default());
            let cars: Vec<CarKind> = only.map_or(CarKind::ALL.to_vec(), |c| vec![c]);
            let (w, h) = (2100 / 3, if only.is_some() { 700 } else { 2450 / cars.len() as u32 });
            for (row, &kind) in cars.iter().enumerate() {
                for (column, turn) in [2.5f32, 1.57, -0.6].into_iter().enumerate() {
                    let place = Vec3::new(column as f32 * 100.0, 0.0, row as f32 * 100.0);
                    let spec = kind.spec();
                    let mut floor = Shape::new();
                    floor.column(Vec3::Y * -0.12, 0.12, (49.0, 49.0), 40, 0x5B4F75);
                    commands.spawn((
                        Mesh3d(meshes.add(floor.build())),
                        MeshMaterial3d(ink.clone()),
                        RenderLayers::layer(SHOW_LAYER),
                        Transform::from_translation(place),
                    ));
                    let who = crate::people::cast::look(row);
                    let colors = (kind, garage::paint(kind));
                    let (body, _) =
                        seat::spawn_car(&mut commands, &mut meshes, &ink, colors, &who, (default(), wear), SHOW_LAYER);
                    let cast = Cast { me: who, cuts: [0, 7, 42, 1200, 15600][row.min(4)], rival: None, rides: Some(kind) };
                    let dolls = [
                        wear.buddy().map(|d| (d, Transform::from_translation(epic::stand(kind)), Cast::default())),
                        wear.bobble().map(|d| (d, epic::dash(kind), cast)),
                    ];
                    for (doll, place, cast) in dolls.into_iter().flatten() {
                        let doll = doll::spawn(&mut commands, &mut meshes, &ink, doll, &cast, false, SHOW_LAYER);
                        commands.entity(doll).insert((place, ChildOf(body)));
                    }
                    if !hurt.is_whole() {
                        let whole = trim::whole(kind, garage::paint(kind), wear);
                        let broken = crate::wear::batter(&whole, sim::Kind::Own(kind), &hurt, true);
                        commands.entity(body).insert(Mesh3d(meshes.add(broken.build())));
                    }
                    commands
                        .entity(body)
                        .insert(Transform::from_translation(place).with_rotation(Quat::from_rotation_y(turn)));
                    let away = if only.is_some() {
                        (spec.half_length * 7.4).max(spec.height * 8.0)
                    } else {
                        (spec.half_length * 3.9).max(spec.height * 6.4)
                    };
                    let middle = place + Vec3::Y * spec.height * 0.52;
                    commands.spawn((
                        Camera3d::default(),
                        Camera {
                            order: -10 + (row * 3 + column) as isize - 21,
                            viewport: Some(bevy::camera::Viewport {
                                physical_position: UVec2::new(column as u32 * w, row as u32 * h),
                                physical_size: UVec2::new(w, h),
                                ..default()
                            }),
                            clear_color: if row + column == 0 {
                                ClearColorConfig::Custom(Color::srgb(0.29, 0.22, 0.43))
                            } else {
                                ClearColorConfig::None
                            },
                            ..default()
                        },
                        RenderTarget::Image(target.clone().into()),
                        Tonemapping::None,
                        DebandDither::Disabled,
                        Msaa::Sample4,
                        RenderLayers::layer(SHOW_LAYER),
                        Projection::Perspective(PerspectiveProjection { fov: 0.22, far: 200.0, ..default() }),
                        Transform::from_translation(middle + Vec3::new(0.0, away * 0.25, away * 1.35))
                            .looking_at(middle, Vec3::Y),
                    ));
                }
            }
        };
        let shoot = move |mut frames: Local<u32>, mut commands: Commands, mut exit: MessageWriter<AppExit>| {
            *frames += 1;
            if *frames == 60 {
                commands.spawn(Screenshot::image(image.clone())).observe(save_to_disk(file.clone()));
            } else if *frames == 110 {
                exit.write(AppExit::Success);
            }
        };
        app.add_systems(Startup, park).add_systems(Update, shoot);
    }
}
