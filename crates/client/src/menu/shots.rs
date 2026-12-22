//! `--menu-shots <dir>`: a scripted player that walks through every menu with
//! pretend keys and clicks, checks where it ends up, and saves pictures.
//! Exits with an error if anything is not as expected.

use bevy::{
    app::AppExit,
    input::{
        ButtonState,
        keyboard::{Key as Logical, KeyboardInput},
        mouse::MouseButtonInput,
    },
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    ui::UiGlobalTransform,
    window::PrimaryWindow,
};
use sim::{CarKind, Mode, Phase};

use super::{Id, Knob, Menu, Page, Spot, Tab};
use crate::{
    Game,
    input::{Controls, Device, pad},
    net::{Session, Status},
    people::{
        Slot,
        barks::{Barks, Moment, Who},
        cast,
    },
    settings::{Screen, Settings},
};

enum Step {
    Wait(f32),
    Key(KeyCode),
    Type(&'static str),
    /// Click an item, this far across its slider or itself.
    Click(Id, f32),
    Release,
    Shot(&'static str),
    Do(fn(&mut World)),
    Check(&'static str, fn(&World) -> bool),
}
use Step::*;

#[derive(Resource)]
struct Script {
    folder: String,
    steps: std::vec::IntoIter<Step>,
    wait: f32,
    /// Frames to let pass as well, since a slow machine needs a few to react.
    frames: u32,
    failures: usize,
}

pub fn add(app: &mut App, folder: String) {
    if let Err(e) = std::fs::create_dir_all(&folder) {
        eprintln!("Could not create {folder}: {e}");
    }
    app.insert_resource(Script {
        folder,
        steps: script().into_iter(),
        // Long enough for the bot to be up to speed among traffic.
        wait: 6.0,
        frames: 0,
        failures: 0,
    })
    .add_systems(First, run);
}

fn page(w: &World) -> Option<Page> {
    let screen = *w.resource::<State<Screen>>().get();
    w.resource::<Menu>().page(screen, w.resource::<Session>().status)
}
fn focus(w: &World) -> Option<Id> {
    w.resource::<Menu>().focus
}
fn my_car(w: &World) -> Option<CarKind> {
    let room = w.resource::<Session>().room.as_ref()?;
    room.players.iter().find(|p| p.id == room.you).map(|p| p.car)
}
fn settings(w: &World) -> &Settings {
    w.resource::<Settings>()
}
fn game(w: &World) -> &Game {
    w.resource::<Game>()
}

fn press_a(w: &mut World) {
    w.resource_mut::<Controls>().wheel.buttons = vec![pad::A];
}
/// The end of a round in another car.
fn show_driver(w: &mut World, car: u8) {
    let mut g = w.resource_mut::<Game>();
    g.begin(crate::MatchSetup { mode: Mode::Race, ..default() }, CarKind::from_index(car), false);
    g.world.skip_intro();
    g.world.car.s = 800.0;
    g.world.car.speed = 45.0;
    g.world.style = 900.0;
    g.world.phase = Phase::Done;
}
fn let_go(w: &mut World) {
    w.resource_mut::<Controls>().wheel.buttons.clear();
}

fn script() -> Vec<Step> {
    use KeyCode::{
        ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Backspace, BracketLeft, BracketRight, Enter,
        Escape, KeyB, KeyP, KeyS, Tab as TabKey,
    };
    const UP: Step = Key(ArrowUp);
    const DOWN: Step = Key(ArrowDown);
    const LEFT: Step = Key(ArrowLeft);
    const RIGHT: Step = Key(ArrowRight);
    const ENTER: Step = Key(Enter);
    const ESC: Step = Key(Escape);
    vec![
        Check("starts at the main menu", |w| page(w) == Some(Page::Main) && game(w).bot),
        Check("no hands on the car", |w| game(w).hands_off),
        Shot("main"),
        UP,
        Check("focus wraps to the bottom", |w| focus(w) == Some(Id::Quit)),
        DOWN,
        // Solo.
        ENTER,
        Check("setup opens on Start", |w| {
            page(w) == Some(Page::Setup) && focus(w) == Some(Id::Start)
        }),
        Shot("setup-golf"),
        UP,
        LEFT,
        Check("cars wrap around to a locked one, which can't be picked", |w| {
            let menu = w.resource::<Menu>();
            menu.car(settings(w)) == (CarKind::Taxi, true) && settings(w).car == CarKind::Coupe
        }),
        Wait(0.5),
        Shot("setup-locked"),
        LEFT,
        Check("past it comes the police car", |w| settings(w).car == CarKind::Police),
        Check("the car on the road has not changed", |w| {
            game(w).world.car.kind == CarKind::Coupe
        }),
        UP,
        RIGHT,
        Check("pattern can be kept", |w| settings(w).same_traffic),
        UP,
        RIGHT,
        Check("traffic is heavy", |w| settings(w).solo.density == 2),
        UP,
        RIGHT,
        Check("mode is race", |w| settings(w).solo.mode == Mode::Race),
        UP,
        RIGHT,
        Check("the road bends", |w| settings(w).solo.road == sim::Road::from_index(1)),
        Check("the course behind the menu is the chosen one", |w| {
            game(w).world.road == sim::Road::from_index(1) && game(w).world.mode == Mode::Race
        }),
        Wait(2.0),
        Shot("setup-race"),
        Wait(7.0),
        Shot("setup-town"),
        Wait(17.0),
        Shot("setup-finish"),
        ESC,
        // Driver.
        Key(KeyS),
        Key(KeyS),
        ENTER,
        Check("the driver page opens on who to be", |w| {
            page(w) == Some(Page::Driver) && focus(w) == Some(Id::Preset)
        }),
        Wait(3.6),
        Shot("driver-prescott"),
        RIGHT,
        Wait(1.0),
        Shot("driver-gus"),
        RIGHT,
        Wait(1.0),
        Shot("driver-inga"),
        RIGHT,
        Wait(1.0),
        Shot("driver-roxy"),
        RIGHT,
        Wait(1.0),
        Shot("driver-doug"),
        RIGHT,
        Wait(1.0),
        Shot("driver-skip"),
        Check("the last one is Skip", |w| settings(w).driver == cast::look(5)),
        RIGHT,
        Check("and round again", |w| settings(w).driver == cast::look(0)),
        DOWN,
        DOWN,
        RIGHT,
        Check("skin steps without changing its tone", |w| {
            let (now, was) = (settings(w).driver.pick(Slot::Skin), cast::look(0).pick(Slot::Skin));
            now.part != was.part && now.colors == was.colors
        }),
        ENTER,
        LEFT,
        Check("Enter leads to the color", |w| {
            focus(w) == Some(Id::Tint(Slot::Skin, 0))
                && settings(w).driver.pick(Slot::Skin).colors[0] == 8
        }),
        DOWN,
        Check("down leaves the colors", |w| focus(w) == Some(Id::Part(Slot::Hair))),
        Click(Id::Tint(Slot::Top, 1), 0.5),
        Release,
        Check("clicking a color changes it", |w| {
            let top = |c: &crate::people::Character| c.pick(Slot::Top).colors[1];
            top(&settings(w).driver) == top(&cast::look(0)) + 1
        }),
        UP,
        UP,
        UP,
        UP,
        UP,
        UP,
        UP,
        UP,
        Check("back up at the driver", |w| focus(w) == Some(Id::Preset)),
        RIGHT,
        LEFT,
        Check("my own look is kept", |w| cast::ready_made(&settings(w).driver).is_none()),
        UP,
        UP,
        ENTER,
        Wait(1.0),
        Shot("driver-random"),
        Click(Id::Part(Slot::Celebration), 0.2),
        Release,
        Wait(1.6),
        Shot("driver-celebration"),
        Click(Id::Preset, 0.2),
        Release,
        ESC,
        Check("back from the driver", |w| focus(w) == Some(Id::OpenDriver)),
        // Settings.
        DOWN,
        ENTER,
        Check("settings open on a tab", |w| focus(w) == Some(Id::Tab(Tab::Audio))),
        DOWN,
        LEFT,
        Check("volume steps down", |w| (settings(w).master - 0.75).abs() < 1e-4),
        Click(Id::Knob(Knob::Music), 0.25),
        Release,
        Check("clicking a slider sets it", |w| (settings(w).music - 0.25).abs() < 0.02),
        Shot("settings-audio"),
        Click(Id::Tab(Tab::Video), 0.5),
        Release,
        DOWN,
        DOWN,
        DOWN,
        ENTER,
        Check("motion is reduced", |w| settings(w).effects == crate::Effects::Reduced),
        Shot("settings-video"),
        ENTER,
        ENTER,
        UP,
        UP,
        UP,
        RIGHT,
        Check("right opens the next tab", |w| w.resource::<Menu>().tab == Tab::Controls),
        DOWN,
        Shot("settings-controls"),
        Click(Id::Tab(Tab::Buttons), 0.5),
        Release,
        Shot("settings-buttons"),
        Click(Id::Tab(Tab::Controls), 0.5),
        Release,
        Click(Id::Knob(Knob::WheelStrength), 1.0),
        Release,
        Check("wheel strength stops at the limit", |w| {
            settings(w).wheel_strength == wheel::limiter::MAX_FORCE
        }),
        Key(BracketLeft),
        Key(KeyP),
        Check("driving shortcuts are off in menus", |w| {
            settings(w).wheel_strength == wheel::limiter::MAX_FORCE && !settings(w).swap_pedals
        }),
        Click(Id::Tab(Tab::Player), 0.5),
        Release,
        DOWN,
        Type("ernbe"),
        Check("typing goes into the field", |w| {
            settings(w).player_name == "Playerernbe" && settings(w).effects == crate::Effects::Full
        }),
        DOWN,
        Type("rn"),
        Check("the plate takes what is typed", |w| settings(w).plate.text() == "FORE 1RN"),
        Shot("settings-player"),
        ESC,
        Check("back to the main menu", |w| {
            page(w) == Some(Page::Main) && focus(w) == Some(Id::OpenSettings)
        }),
        // Multiplayer.
        UP,
        UP,
        ENTER,
        Check("lobby starts outside a room", |w| page(w) == Some(Page::Door)),
        Shot("door"),
        DOWN,
        Type("full"),
        ENTER,
        Check("connecting", |w| page(w) == Some(Page::Connecting)),
        Shot("connecting"),
        Wait(1.2),
        Check("a full room says so", |w| w.resource::<Session>().error.is_some()),
        Shot("door-error"),
        Key(Backspace),
        Key(Backspace),
        Key(Backspace),
        Key(Backspace),
        Type("wxyz"),
        ENTER,
        Wait(1.2),
        Check("in a room as a guest", |w| {
            page(w) == Some(Page::Room) && focus(w) == Some(Id::Ready)
        }),
        Check("the room knows which car I picked", |w| my_car(w) == Some(CarKind::Police)),
        Shot("room-guest"),
        ENTER,
        Check("ready", |w| {
            w.resource::<Session>().room.as_ref().is_some_and(|r| r.players[2].ready)
        }),
        ESC,
        Check("first Esc only points at Leave", |w| {
            page(w) == Some(Page::Room) && focus(w) == Some(Id::Leave)
        }),
        ESC,
        Check("second Esc leaves", |w| page(w) == Some(Page::Door)),
        Click(Id::Create, 0.5),
        Release,
        Wait(1.2),
        Check("in a room as the host", |w| focus(w) == Some(Id::StartMatch)),
        Click(Id::Car, 0.3),
        Release,
        Check("the room hears nothing of a locked car", |w| my_car(w) == Some(CarKind::Police)),
        Click(Id::Car, 0.3),
        Release,
        Check("picking a car in the room tells everyone", |w| my_car(w) == Some(CarKind::Coupe)),
        Key(ArrowLeft),
        Key(ArrowLeft),
        Key(ArrowLeft),
        Shot("room-host"),
        Click(Id::StartMatch, 0.5),
        Release,
        Check("the match uses the car I picked", |w| {
            game(w).world.car.kind == CarKind::Bus
        }),
        Check("the match starts with a person driving", |w| {
            page(w).is_none() && !game(w).bot && !game(w).hands_off
        }),
        ESC,
        Check("online play keeps going behind the menu", |w| {
            page(w) == Some(Page::Pause) && !game(w).paused && game(w).hands_off
        }),
        Shot("pause-online"),
        ESC,
        Wait(5.0),
        Check("results", |w| page(w) == Some(Page::Results)),
        Wait(3.0),
        Shot("results-golf"),
        ENTER,
        Check("rematch returns to the room", |w| {
            page(w) == Some(Page::Room) && w.resource::<Session>().status == Status::Lobby
        }),
        Click(Id::Mode, 0.5),
        Release,
        Click(Id::StartMatch, 0.1),
        Release,
        Check("a race starts", |w| game(w).world.mode == Mode::Race && page(w).is_none()),
        Wait(5.5),
        Shot("results-race"),
        ESC,
        ESC,
        ESC,
        Check("all the way back", |w| page(w) == Some(Page::Main)),
        // Solo play and pause.
        UP,
        ENTER,
        ENTER,
        Check("solo starts", |w| page(w).is_none() && !game(w).paused && !game(w).hands_off),
        Key(BracketRight),
        Key(TabKey),
        Check("driving shortcuts edit the settings", |w| {
            settings(w).view == crate::settings::View::Far
        }),
        Key(KeyB),
        Wait(0.6),
        ENTER,
        Check("Enter skips the introduction", |w| game(w).intro().is_none()),
        Wait(6.0),
        Shot("hud"),
        Do(|w| { w.resource_mut::<Barks>().say(Who::Commentator, Moment::Crash); }),
        Wait(0.5),
        Shot("caption-commentator"),
        Do(|w| { w.resource_mut::<Barks>().say(Who::Driver(1), Moment::Streak); }),
        Wait(0.5),
        Shot("caption-driver"),
        ESC,
        Check("solo play pauses", |w| {
            page(w) == Some(Page::Pause)
                && game(w).paused
                && w.resource::<Controls>().drive.throttle == 0.0
        }),
        Shot("pause-solo"),
        DOWN,
        DOWN,
        ENTER,
        Check("settings over play", |w| page(w) == Some(Page::Settings) && game(w).paused),
        ESC,
        Check("back to pause", |w| focus(w) == Some(Id::OpenSettings)),
        ESC,
        Check("back to driving", |w| page(w).is_none() && !game(w).paused),
        // Over the line, then again with a gamepad.
        Do(|w| {
            let mut g = w.resource_mut::<Game>();
            g.world.style = 1261.0;
            g.tally = crate::finale::Tally { near: 900.0, drift: 361.0 };
            g.world.phase = Phase::Done;
        }),
        Do(press_a),
        Check("a press on the line does not start over", |w| {
            game(w).world.phase == Phase::Done
        }),
        Do(let_go),
        Shot("finish-line"),
        Wait(1.4),
        Shot("finish-driver"),
        Check("points that the bot drove for are not saved", |w| settings(w).style_points == 0),
        Do(press_a),
        Check("A skips the slow motion", |w| {
            game(w).world.phase == Phase::Done
                && game(w).finale.is_some_and(|f| f.age >= crate::finale::LENGTH)
        }),
        Do(let_go),
        Shot("finish"),
        // The ball drops into the hole, with the player at the wheel.
        Do(|w| {
            let mut g = w.resource_mut::<Game>();
            let setup = crate::MatchSetup { mode: Mode::Golf, ..default() };
            g.begin(setup, CarKind::Coupe, false);
            g.world.skip_intro();
        }),
        Wait(4.0),
        // The longest texts that come up.
        Do(|w| {
            w.resource_mut::<Settings>().units = crate::settings::Units::Metric;
            let mut g = w.resource_mut::<Game>();
            g.best = Some(188.8);
            (g.world.style, g.world.strokes) = (28_888.0, 28);
            (g.world.combo, g.world.combo_left) = (28, 3.0);
            (g.world.car.speed, g.world.played) = (88.0, 188 * sim::TICK_RATE);
        }),
        Shot("hud-widest"),
        Do(|w| {
            w.resource_mut::<Settings>().units = crate::settings::Units::Standard;
            let mut g = w.resource_mut::<Game>();
            g.world.style = 5300.0;
            g.tally = crate::finale::Tally { near: 5000.0, drift: 0.0 };
            g.world.strokes = 4;
            g.world.ball.pos = sim::Vec3 { x: 1.0, y: sim::BALL_RADIUS, s: sim::COURSE_LENGTH - 3.0 };
            g.world.ball.vel = sim::Vec3 { x: 0.0, y: 0.0, s: 14.0 };
            g.world.phase = Phase::Done;
        }),
        Shot("finish-hole"),
        Wait(5.0),
        Check("style points are saved once", |w| settings(w).style_points == 5300),
        Shot("finish-golf"),
        Do(|w| show_driver(w, 1)),
        Wait(4.2),
        Shot("driver-shot-1"),
        Do(|w| show_driver(w, 3)),
        Wait(4.2),
        Shot("driver-shot-3"),
        Do(|w| show_driver(w, 4)),
        Wait(4.2),
        Shot("driver-shot-4"),
        Do(|w| show_driver(w, 6)),
        Wait(4.2),
        Shot("driver-shot-6"),
        Wait(1.0),
        Do(press_a),
        Check("A plays again", |w| {
            game(w).world.phase != Phase::Done && w.resource::<Controls>().device == Device::Gamepad
        }),
        Do(let_go),
        ESC,
        UP,
        ENTER,
        Check("quit to menu", |w| page(w) == Some(Page::Main) && game(w).bot),
        Wait(0.5),
    ]
}

fn run(world: &mut World) {
    // Whoever is at the computer may be typing in another window, or in this one
    // by mistake. Only the script's own input counts.
    world.resource_mut::<Messages<KeyboardInput>>().clear();
    world.resource_mut::<Messages<MouseButtonInput>>().clear();
    let dt = world.resource::<Time<Real>>().delta_secs().min(0.1);
    let mut script = world.resource_mut::<Script>();
    script.wait -= dt;
    script.frames = script.frames.saturating_sub(1);
    if script.wait > 0.0 || script.frames > 0 {
        return;
    }
    script.wait = 0.15;
    script.frames = 6;
    let Some(step) = script.steps.next() else {
        let failures = script.failures;
        println!("Menu walk finished with {failures} failures");
        world.write_message(if failures == 0 { AppExit::Success } else { AppExit::error() });
        // Never fires again before the game closes.
        world.resource_mut::<Script>().wait = f32::MAX;
        return;
    };
    let Ok(window) = world.query_filtered::<Entity, With<PrimaryWindow>>().single(world) else {
        return;
    };
    let mouse = |world: &mut World, state| {
        world.write_message(MouseButtonInput { button: MouseButton::Left, state, window });
    };
    if world.get::<Window>(window).is_some_and(|w| w.focused) {
        println!("note: this window has the keyboard focus");
    }
    match step {
        Wait(seconds) => world.resource_mut::<Script>().wait = seconds,
        Key(code) => tap(world, window, code, None),
        Type(text) => text.chars().for_each(|c| tap(world, window, letter(c), Some(c))),
        Click(id, across) => {
            let slider = matches!(id, Id::Knob(_));
            let target = if slider { Spot::Track(id) } else { Spot::Item(id) };
            let found = world
                .query::<(&Spot, &ComputedNode, &UiGlobalTransform)>()
                .iter(world)
                .find(|(spot, ..)| **spot == target)
                .map(|(_, n, t)| t.translation + Vec2::new((across - 0.5) * n.size.x, 0.0));
            if found.is_none() {
                println!("FAIL  nothing to click for {id:?}");
                world.resource_mut::<Script>().failures += 1;
            }
            world.resource_mut::<Menu>().fake_cursor = found;
            mouse(world, ButtonState::Pressed);
        }
        Do(what) => what(world),
        Release => mouse(world, ButtonState::Released),
        Shot(name) => {
            let mut script = world.resource_mut::<Script>();
            script.wait = 0.4;
            let path = format!("{}/{name}.png", script.folder);
            world.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        }
        Check(what, test) => {
            let passed = test(world);
            println!("{}  {what}", if passed { "ok  " } else { "FAIL" });
            if !passed {
                println!("      page {:?}, focus {:?}", page(world), focus(world));
            }
            let mut script = world.resource_mut::<Script>();
            script.failures += usize::from(!passed);
            script.wait = 0.0;
            script.frames = 0;
        }
    }
}

/// Press and release at once.
fn tap(world: &mut World, window: Entity, key_code: KeyCode, text: Option<char>) {
    for state in [ButtonState::Pressed, ButtonState::Released] {
        world.write_message(KeyboardInput {
            key_code,
            logical_key: Logical::Character(text.map_or("".into(), |c| c.to_string().into())),
            state,
            text: text.map(|c| c.to_string().into()),
            repeat: false,
            window,
        });
    }
}

/// So that shortcuts on the same key would fire if they were not blocked.
fn letter(c: char) -> KeyCode {
    match c {
        'e' => KeyCode::KeyE,
        'r' => KeyCode::KeyR,
        'n' => KeyCode::KeyN,
        'b' => KeyCode::KeyB,
        _ => KeyCode::F24,
    }
}
