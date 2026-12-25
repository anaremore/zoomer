//! The badge for a place on the leaderboards, at the end of a round. The higher the place,
//! the more of a show.

use bevy::{prelude::*, text::FontSize};
use sim::{Event, Phase};
use std::f32::consts::{PI, TAU};

use crate::{
    Game, audio,
    boards::Boards,
    clips::Told,
    hud::{ACCENT, CREAM, DIM, EMPTY, PANEL, PINK},
    menu::Menu,
    net::{Session, Status},
    scene::Draw,
    settings::Settings,
};

const INK: Color = Color::srgb(0.14, 0.11, 0.23);
/// The badge without its rays, in pixels of the page.
const SIZE: (f32, f32) = (260.0, 300.0);
const SEAL: f32 = 160.0;
/// Seconds it takes to land, and then for the confetti to be gone.
const LAND: f32 = 0.45;
const PARTY: f32 = 3.2;

/// A place worth a badge: the one of all time if it is among the first three there,
/// otherwise that of the week.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Honor {
    pub rank: u32,
    pub of: u32,
    pub always: bool,
    /// The place on the other board.
    pub also: Option<u32>,
    /// Among motorcycles.
    pub rode: bool,
}

impl Honor {
    pub fn new(week: protocol::Place, always: protocol::Place, rode: bool) -> Option<Self> {
        let all_time = |(rank, of): (u32, u32)| Self { rank, of, always: true, also: week.map(|w| w.0), rode };
        let first = always.filter(|a| a.0 <= 3 || week.is_none()).map(all_time);
        first.or_else(|| week.map(|(rank, of)| Self { rank, of, always: false, also: always.map(|a| a.0), rode }))
    }

    fn look(&self) -> Look {
        let look = |metal, light, size| Look { metal, light, ink: INK, size, star: true, rays: 0.0, crown: false, confetti: 0 };
        match self.rank {
            1 => Look { rays: 0.35, crown: true, confetti: 44, ..look(ACCENT, Color::srgb(1.0, 0.87, 0.48), 1.0) },
            2 => Look { rays: 0.18, confetti: 22, ..look(Color::srgb(0.66, 0.70, 0.80), Color::srgb(0.92, 0.94, 0.98), 0.94) },
            3 => Look { confetti: 14, ..look(Color::srgb(0.74, 0.42, 0.22), Color::srgb(0.95, 0.68, 0.44), 0.9) },
            4..=10 => Look { ink: CREAM, ..look(Color::srgb(0.72, 0.06, 0.40), PINK, 0.82) },
            _ => Look { ink: CREAM, star: false, ..look(DIM, EMPTY, 0.74) },
        }
    }
}

struct Look {
    metal: Color,
    light: Color,
    ink: Color,
    size: f32,
    /// Points around the seal.
    star: bool,
    /// How fast the rays behind it turn, rad/s. None if it is 0.
    rays: f32,
    crown: bool,
    confetti: usize,
}

#[derive(Component)]
struct Badge {
    honor: Honor,
    age: f32,
}

#[derive(Component)]
struct Rays(f32);

/// A bit of confetti: how it flies off, and how fast it turns.
#[derive(Component)]
struct Bit(Vec2, f32);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (come_and_go, animate).chain().after(Draw).in_set(Told));
}

/// Something in the middle of the badge, across from (0, 0).
fn middle(size: Vec2, at: Vec2) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(SIZE.0 / 2.0 + at.x - size.x / 2.0),
        top: px(130.0 + at.y - size.y / 2.0),
        width: px(size.x),
        height: px(size.y),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

fn turned(angle: f32) -> UiTransform {
    UiTransform { rotation: Rot2::radians(angle), ..default() }
}

fn come_and_go(
    mut commands: Commands,
    assets: Res<AssetServer>,
    game: Res<Game>,
    menu: Res<Menu>,
    (session, settings): (Res<Session>, Res<Settings>),
    boards: Option<Res<Boards>>,
    shown: Query<(Entity, &Badge)>,
    mut sounds: MessageWriter<audio::GameEvent>,
) {
    let results = session.status == Status::Results;
    // After the cut to the driver, where there is room for it.
    let solo = !menu.open && game.world.phase == Phase::Done && game.finale.is_none_or(|f| f.applause().is_some());
    let honor = boards.and_then(|b| match results {
        true => b.match_honor(),
        false if solo && session.status != Status::Playing => b.honor(),
        false => None,
    });
    if let Ok((old, badge)) = shown.single() {
        if Some(badge.honor) == honor {
            return;
        }
        commands.entity(old).despawn();
    }
    let Some(honor) = honor else { return };
    if honor.rank <= 10 {
        sounds.write(audio::GameEvent(Event::StyleStroke));
    }
    let bold: Handle<Font> = assets.load("embedded://zoomer/fonts/Kanit-BoldItalic.ttf");
    let write = |text: String, size: f32, color: Color| {
        let font = TextFont { font: bold.clone().into(), font_size: FontSize::Px(size), ..default() };
        (Text::new(text), font, TextColor(color), TextLayout::no_wrap())
    };
    let look = honor.look();
    let mut place = Node { position_type: PositionType::Absolute, width: px(SIZE.0), height: px(SIZE.1), ..default() };
    if results {
        (place.right, place.top) = (px(20), px(24));
    } else {
        (place.left, place.top) = (percent(4), percent(14));
    }
    let badge = commands.spawn((Badge { honor, age: 0.0 }, place, UiTransform::default(), GlobalZIndex(4))).id();
    commands.entity(badge).with_children(|all| {
        if look.rays > 0.0 {
            let rays = Node { justify_content: default(), ..middle(Vec2::ZERO, Vec2::ZERO) };
            all.spawn((Rays(look.rays), rays, UiTransform::default())).with_children(|rays| {
                for i in 0..9 {
                    // Every other one is shorter.
                    let size = Vec2::new(18.0, if i % 2 == 0 { 340.0 } else { 270.0 });
                    let node = Node {
                        position_type: PositionType::Absolute,
                        left: px(-size.x / 2.0),
                        top: px(-size.y / 2.0),
                        width: px(size.x),
                        height: px(size.y),
                        border_radius: BorderRadius::all(px(9)),
                        ..default()
                    };
                    rays.spawn((node, BackgroundColor(look.light.with_alpha(0.42)), turned(i as f32 * PI / 9.0)));
                }
            });
        }
        // Three little points, half behind a band.
        if look.crown {
            for (x, y, size) in [(-34.0, -96.0, 34.0), (0.0, -104.0, 42.0), (34.0, -96.0, 34.0)] {
                all.spawn((middle(Vec2::splat(size), Vec2::new(x, y)), BackgroundColor(INK), turned(PI / 4.0)));
                all.spawn((middle(Vec2::splat(size - 11.0), Vec2::new(x, y)), BackgroundColor(ACCENT), turned(PI / 4.0)));
            }
        }
        // A dark edge, then the metal, then a lighter middle.
        let points = if look.star { 4 } else { 0 };
        for (grow, color) in [(14.0, INK), (0.0, look.metal)] {
            for i in 0..points {
                let size = Vec2::splat(SEAL * 0.86 + grow);
                all.spawn((middle(size, Vec2::ZERO), BackgroundColor(color), turned(i as f32 * TAU / 16.0)));
            }
            if points == 0 {
                let round = Node { border_radius: BorderRadius::MAX, ..middle(Vec2::splat(SEAL * 0.9 + grow), Vec2::ZERO) };
                all.spawn((round, BackgroundColor(color)));
            }
        }
        let round = Node { border_radius: BorderRadius::MAX, border: UiRect::all(px(5)), ..middle(Vec2::splat(SEAL * 0.84), Vec2::ZERO) };
        let number = format!("#{}", honor.rank);
        let size = [82.0, 82.0, 82.0, 66.0, 52.0][number.len().min(4)];
        all.spawn((round, BackgroundColor(look.light), BorderColor::all(INK))).with_child((
            write(number, size, look.ink),
            TextShadow { offset: Vec2::splat(3.0), color: if look.ink == INK { look.metal } else { INK } },
            Node { margin: UiRect::right(px(6)), ..default() },
        ));
        let ribbon = Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            top: px(204),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            ..default()
        };
        all.spawn((ribbon, turned(-0.05))).with_children(|ribbon| {
            let title = if honor.always { "OF ALL TIME" } else { "THIS WEEK" };
            let plate = Node { padding: UiRect::axes(px(18), px(0)), border: UiRect::all(px(4)), ..default() };
            let (back, front) = if look.star { (look.metal, look.ink) } else { (EMPTY, CREAM) };
            ribbon
                .spawn((plate, BackgroundColor(back), BorderColor::all(INK)))
                .with_child(write(title.into(), 30.0, front));
            let also = honor.also.map_or(String::new(), |n| {
                format!("   #{n} {}", if honor.always { "this week" } else { "of all time" })
            });
            let plate = Node { padding: UiRect::axes(px(12), px(1)), margin: UiRect::top(px(-3)), ..default() };
            let players = match (honor.rode, honor.of) {
                (false, 1) => "player",
                (false, _) => "players",
                (true, 1) => "rider",
                (true, _) => "riders",
            };
            ribbon
                .spawn((plate, BackgroundColor(PANEL)))
                .with_child(write(format!("{} {players}{also}", honor.of), 18.0, CREAM));
        });
        for i in 0..if settings.effects.throws_paper() { look.confetti } else { 0 } {
            // Spread evenly enough by the golden angle, all of them a little different.
            let (turn, far) = (i as f32 * 2.4, 0.55 + 0.45 * (i as f32 * 0.618).fract());
            let way = Vec2::new(turn.cos() * 330.0, turn.sin() * 260.0 - 240.0) * far;
            let color = [ACCENT, PINK, CREAM, Color::srgb(0.10, 0.66, 0.60)][i % 4];
            let size = Vec2::new(9.0, if i % 3 == 0 { 9.0 } else { 17.0 });
            all.spawn((Bit(way, turn.sin() * 9.0), middle(size, Vec2::ZERO), BackgroundColor(color), UiTransform::default(), ZIndex(-1)));
        }
    });
}

fn animate(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut badge: Query<(&mut Badge, &mut UiTransform), (Without<Rays>, Without<Bit>)>,
    mut rays: Query<(&Rays, &mut UiTransform), Without<Bit>>,
    mut bits: Query<(Entity, &Bit, &mut UiTransform, &mut BackgroundColor)>,
) {
    let Ok((mut badge, mut whole)) = badge.single_mut() else { return };
    // One slow picture must not swallow the entrance.
    badge.age += time.delta_secs().min(0.05);
    let age = badge.age;
    // Drops in from above the page, a little too far, and settles.
    let t = (age / LAND).min(1.0);
    let past = 1.0 - (1.0 - t).powi(3) * (1.0 - 2.7 * t);
    let breath = 1.0 + if badge.honor.rank == 1 { 0.02 * (age * 3.0).sin() * t } else { 0.0 };
    whole.scale = Vec2::splat((2.2 - 1.2 * past).max(0.0) * breath * badge.honor.look().size);
    whole.rotation = Rot2::radians((1.0 - past) * 0.5 - 0.06);
    for (Rays(speed), mut turn) in &mut rays {
        turn.rotation = Rot2::radians(age * speed);
    }
    let flight = (age - LAND * 0.6).max(0.0);
    for (bit, Bit(way, spin), mut place, mut color) in &mut bits {
        if flight > PARTY {
            commands.entity(bit).despawn();
            continue;
        }
        // Air slows them down, and they flutter to the ground.
        let out = *way * (1.0 - (-2.2 * flight).exp());
        let fall = 150.0 * flight * flight.min(1.2);
        place.translation = Val2::px(out.x + (flight * 4.0 + spin).sin() * 8.0, out.y + fall);
        place.rotation = Rot2::radians(spin * flight);
        color.0.set_alpha(((PARTY - flight) / 0.8).clamp(0.0, 1.0) * f32::from(flight > 0.0));
    }
}
