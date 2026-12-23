//! The part diagram next to the speed: the car from above, with what is broken lit up.
//! Only there while something is that can be felt, or while standing outside. See `sim::Damage`.

use bevy::{prelude::*, text::FontSize};
use sim::{Damage, Part};

use crate::{
    Game,
    hud::{ACCENT, CREAM, PANEL},
    scene::Draw,
};

/// Broken. Not red, which is for tail lights.
const BROKEN: Color = Color::srgb(0.88, 0.45, 0.24);
const FINE: Color = Color::srgb(0.40, 0.34, 0.53);

#[derive(Component)]
struct Diagram;
#[derive(Component)]
struct Trouble;
#[derive(Component)]
struct Light(Part);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, show.after(Draw));
}

/// Left, top, width and height of a part in the diagram, front at the top. Bikes have fewer.
fn outline(part: Part, bike: bool) -> Option<[f32; 4]> {
    if bike {
        return Some(match part {
            Part::FrontLeft => [34.0, 4.0, 10.0, 28.0],
            Part::RearLeft => [34.0, 90.0, 10.0, 28.0],
            Part::Steering => [12.0, 35.0, 54.0, 6.0],
            Part::Engine => [30.0, 46.0, 18.0, 20.0],
            Part::Drivetrain => [36.0, 69.0, 6.0, 18.0],
            Part::Nose => [25.0, 0.0, 28.0, 3.0],
            Part::Tail => [25.0, 121.0, 28.0, 4.0],
            Part::Left => [21.0, 46.0, 5.0, 40.0],
            Part::Right => [52.0, 46.0, 5.0, 40.0],
            Part::FrontRight | Part::RearRight => return None,
        });
    }
    Some(match part {
        Part::FrontLeft => [0.0, 20.0, 11.0, 26.0],
        Part::FrontRight => [67.0, 20.0, 11.0, 26.0],
        Part::RearLeft => [0.0, 82.0, 11.0, 26.0],
        Part::RearRight => [67.0, 82.0, 11.0, 26.0],
        Part::Engine => [24.0, 12.0, 30.0, 22.0],
        Part::Steering => [17.0, 39.0, 44.0, 6.0],
        Part::Drivetrain => [35.0, 50.0, 8.0, 58.0],
        Part::Nose => [15.0, 0.0, 48.0, 7.0],
        Part::Tail => [15.0, 118.0, 48.0, 7.0],
        Part::Left => [15.0, 50.0, 6.0, 28.0],
        Part::Right => [57.0, 50.0, 6.0, 28.0],
    })
}

pub fn spawn(commands: &mut Commands, parent: Entity, font: Handle<Font>) {
    let node = Node {
        position_type: PositionType::Absolute,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        padding: UiRect::axes(px(14), px(12)),
        border: UiRect::left(px(6)),
        // Above the speed.
        right: px(28),
        bottom: px(28 + 204 + 14),
        width: px(196),
        ..default()
    };
    let words = TextFont { font: font.into(), font_size: FontSize::Px(19.0), ..default() };
    commands
        .spawn((ChildOf(parent), Diagram, node, BackgroundColor(PANEL), BorderColor::all(BROKEN), Visibility::Hidden))
        .with_children(|panel| {
            panel.spawn(Node { width: px(78), height: px(125), ..default() }).with_children(|car| {
                for part in Part::ALL {
                    let [left, top, width, height] = outline(part, false).unwrap_or_default().map(px);
                    let place = Node { position_type: PositionType::Absolute, left, top, width, height, ..default() };
                    car.spawn((Light(part), place, BackgroundColor(FINE)));
                }
            });
            let place = Node { margin: UiRect::top(px(8)), ..default() };
            panel.spawn((Trouble, Text::new(""), words, TextColor(CREAM), TextLayout::justify(Justify::Center), place));
        });
}

/// What is wrong with a part, in a word or two.
fn trouble(part: Part, damage: &Damage) -> &'static str {
    let broken = damage.step(part) >= 2;
    match part {
        Part::Engine if damage.level(part) >= sim::WORST => "Engine dead",
        Part::Engine if broken => "Engine failing",
        Part::Engine => "Engine rough",
        Part::Drivetrain if broken => "Gears missing",
        Part::Drivetrain => "Gears slipping",
        Part::Steering if broken => "Steering bent",
        Part::Steering => "Steering loose",
        _ if part.is_tire() && broken => "Flat tire",
        _ if part.is_tire() => "Tire losing air",
        _ => "Bodywork",
    }
}

/// What to write under it: the worst, and how much else there is.
fn summary(damage: &Damage) -> String {
    let hurt = || Part::ALL.into_iter().filter(|p| !p.is_panel() && damage.step(*p) > 0);
    let Some(worst) = hurt().max_by_key(|p| damage.level(*p)) else {
        return trouble(Part::Nose, damage).into();
    };
    match hurt().count() {
        1 => trouble(worst, damage).into(),
        n => format!("{}\nand {} more", trouble(worst, damage), n - 1),
    }
}

fn show(
    game: Res<Game>,
    mut shown: Local<(Damage, bool, bool, bool)>,
    mut diagram: Single<&mut Visibility, With<Diagram>>,
    mut words: Single<&mut Text, With<Trouble>>,
    mut lights: Query<(&Light, &mut BackgroundColor, &mut Node)>,
) {
    let (damage, bike) = (game.world.car.damage, game.world.car.kind.is_bike());
    let bright = (game.world.time * 5.0).sin() > -0.4;
    // Dents alone don't matter to anyone who is driving.
    let alive = game.world.life == sim::Life::Alive;
    let on = alive && damage.needs_work() && (damage.needs_mechanic() || game.world.foot.is_some());
    if *shown == (damage, bright, on, bike) {
        return;
    }
    let same = shown.0 == damage;
    let changed = shown.3 != bike;
    *shown = (damage, bright, on, bike);
    for (light, _, mut node) in lights.iter_mut().filter(|_| changed) {
        let place = outline(light.0, bike);
        node.display = if place.is_some() { Display::Flex } else { Display::None };
        [node.left, node.top, node.width, node.height] = place.unwrap_or_default().map(px);
    }
    diagram.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    if !damage.needs_work() {
        return;
    }
    for (light, mut color, _) in &mut lights {
        let part = light.0;
        let new = match damage.step(part) {
            0 => FINE,
            1 => ACCENT,
            // What stops the car from driving well keeps asking for attention.
            _ if part.is_panel() || bright => BROKEN,
            _ => BROKEN.mix(&FINE, 0.6),
        };
        color.set_if_neq(BackgroundColor(new));
    }
    if !same {
        words.0 = summary(&damage);
    }
}
