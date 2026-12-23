//! `--prompts <dir>`: a hidden run that takes a picture of what the game says to press, for every kind of device:
//! beside the own car, beside a broken one with the list of all buttons open, and in a car that doesn't drive any
//! more. At the end everything there is to draw, on dark and on bright. With `--size` and `--calm` as always.
//!
//! `--hands xbox`, or `playstation`, `nintendo`, `wheel` or `g920`: any other hidden run believes that the player
//! holds one of these. No device gets opened for it.

use bevy::{app::AppExit, prelude::*, render::view::screenshot::save_to_disk};
use sim::{Body, Damage, Part, Phase, Walker};
use wheel::Rim;

use super::{LOOKS, Look, Marked, Style, key, mark};
use crate::{
    Game, MatchSetup,
    input::{Controls, Device},
    menu::{INK, Menu},
    hud::CREAM,
    offscreen::Canvas,
    scene::Draw,
    settings::Settings,
};

const HANDS: [&str; 6] = ["keyboard", "xbox", "playstation", "nintendo", "wheel", "g920"];
const SCENES: [&str; 3] = ["beside", "broken", "stuck"];

#[derive(Resource)]
struct Hands(usize);

#[derive(Resource)]
struct Rehearsal {
    folder: String,
    now: usize,
    since: f32,
    taken: bool,
}

pub fn plugin(app: &mut App) {
    let args: Vec<String> = std::env::args().collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned());
    let hands = value("--hands").and_then(|h| HANDS.iter().position(|x| *x == h));
    if let Some(hands) = hands {
        app.insert_resource(Hands(hands));
    }
    app.add_systems(First, hold.run_if(resource_exists::<Hands>));
    let Some(folder) = value("--prompts") else { return };
    if let Err(e) = std::fs::create_dir_all(&folder) {
        eprintln!("Could not create {folder}: {e}");
    }
    app.insert_resource(Hands(0))
        // For the shaders to be ready.
        .insert_resource(Rehearsal { folder, now: 0, since: -8.0, taken: false })
        .add_systems(First, scene.before(hold))
        .add_systems(PreUpdate, help.after(bevy::input::InputSystems))
        .add_systems(Update, picture.after(Draw));
}

fn hold(hands: Res<Hands>, mut controls: ResMut<Controls>) {
    let c = &mut *controls;
    let (device, style, rim) = match HANDS[hands.0] {
        "xbox" => (Device::Gamepad, wheel::Style::Xbox, Rim::Other),
        "playstation" => (Device::Gamepad, wheel::Style::PlayStation, Rim::Other),
        "nintendo" => (Device::Gamepad, wheel::Style::Nintendo, Rim::Other),
        "wheel" => (Device::Wheel, wheel::Style::Xbox, Rim::PlayStation),
        "g920" => (Device::Wheel, wheel::Style::Xbox, Rim::Xbox),
        _ => (Device::Keyboard, wheel::Style::Xbox, Rim::Other),
    };
    (c.device, c.pad.style, c.wheel.rim) = (device, style, rim);
    c.pad.name = (device == Device::Gamepad).then(|| "Gamepad".into());
    c.wheel.device = (device == Device::Wheel).then(|| "Wheel".into());
}

/// The list of all buttons is open for the second scene only.
fn help(it: Res<Rehearsal>, mut open: Local<bool>, mut keys: ResMut<ButtonInput<KeyCode>>) {
    keys.release(KeyCode::KeyH);
    let wanted = it.since > 0.2 && it.now % SCENES.len() == 1;
    if *open != wanted {
        *open = wanted;
        keys.press(KeyCode::KeyH);
    }
}

fn scene(
    mut it: ResMut<Rehearsal>,
    (mut game, mut menu, mut settings): (ResMut<Game>, ResMut<Menu>, ResMut<Settings>),
    (mut hands, mut controls): (ResMut<Hands>, ResMut<Controls>),
    time: Res<Time<Real>>,
) {
    menu.automated = true;
    settings.commentator = false;
    let fresh = it.since == 0.0 || it.since == -8.0;
    it.since += time.delta_secs().min(0.05);
    let what = it.now % SCENES.len();
    hands.0 = (it.now / SCENES.len()).min(HANDS.len() - 1);
    if fresh {
        let setup = MatchSetup { road: game.road, seed: 7, density: 1, ..default() };
        let kind = settings.car;
        game.at = Some(900.0);
        game.begin(setup, kind, false);
        game.world.skip_intro();
    }
    (game.paused, game.hands_off, game.bot) = (false, false, false);
    controls.orbit = Vec2::new(0.35, -0.2);
    let w = &mut game.world;
    w.phase = Phase::Playing;
    let mut damage = Damage::default();
    if what > 0 {
        damage.set(Part::Engine, 100);
        damage.set(Part::FrontLeft, 90);
    }
    if what == 2 {
        (w.car.damage, w.car.speed) = (damage, 0.0);
        return;
    }
    let body = Body { x: 2.0, s: 940.0, yaw: 0.0, vx: 0.0, vs: 0.0, ..w.car.body() };
    let own = w.ride;
    w.abandon(own, body, damage);
    w.car.damage = damage;
    let ahead = if what == 1 { 1.4 } else { -0.4 };
    w.foot = Some(Walker::at(body.x - body.half_width - 0.5, body.s + ahead, 0.2));
}

/// Every look there is, in three sizes.
fn sheet(commands: &mut Commands) {
    let names = |look| match look {
        Look::Key => ["C", "Enter", "Space", "Shift", "Esc", "Tab", "Left Ctrl", "Page Up", "F10", ";"].map(key).join(" "),
        Look::Button => ["8", "L2", "Share", "Options", "Gas pedal"].map(|n| mark(look, n)).join(" "),
        Look::Green => mark(look, "A"),
        Look::Red => mark(look, "B"),
        Look::Blue => mark(look, "X"),
        Look::Yellow => mark(look, "Y"),
        Look::LeftShoulder => mark(look, "LB"),
        Look::RightShoulder => mark(look, "R1"),
        Look::Trigger => ["Left trigger", "R2"].map(|n| mark(look, n)).join(" "),
        look => mark(look, "Name"),
    };
    let all = LOOKS.map(names).join(" ");
    let half = Node { width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, row_gap: px(14), padding: UiRect::all(px(30)), ..default() };
    for (left, back, color) in [(0.0, Color::srgb(0.10, 0.08, 0.17), CREAM), (50.0, Color::srgb(0.95, 0.88, 0.70), INK)] {
        let node = Node { position_type: PositionType::Absolute, left: percent(left), width: percent(50), ..half.clone() };
        commands.spawn((node, GlobalZIndex(90), BackgroundColor(back))).with_children(|all_sizes| {
            for size in [18.0, 30.0, 44.0] {
                let style = Style { size, heavy: false, color, shadow: 0.0, center: false, wrap: true };
                all_sizes.spawn(Marked::new(format!("Hold {all} to go on"), style));
            }
        });
    }
}

fn picture(mut commands: Commands, mut it: ResMut<Rehearsal>, canvas: Res<Canvas>, mut exit: MessageWriter<AppExit>) {
    if it.now == HANDS.len() * SCENES.len() {
        if !it.taken {
            it.taken = true;
            sheet(&mut commands);
        } else if it.since > 1.0 && it.since < 90.0 {
            commands.spawn(canvas.shot()).observe(save_to_disk(format!("{}/sheet.png", it.folder)));
            it.since = 100.0;
        } else if it.since > 101.0 {
            exit.write(AppExit::Success);
        }
        return;
    }
    if it.since > 1.0 && !it.taken {
        it.taken = true;
        let name = format!("{}/{}-{}.png", it.folder, SCENES[it.now % SCENES.len()], HANDS[it.now / SCENES.len()]);
        commands.spawn(canvas.shot()).observe(save_to_disk(name));
    }
    if it.since > 1.4 {
        (it.now, it.since, it.taken) = (it.now + 1, 0.0, false);
    }
}
