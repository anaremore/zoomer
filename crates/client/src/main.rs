//! Golf prototype: one straight road, box vehicles, a ball and a hole.
//!
//! `--bot` lets the computer play. `--race` starts in race mode and
//! `--car <0-6>` picks the car. `--screenshots <dir>` saves a few pictures while the bot plays, then exits.

mod art;
mod audio;
mod garage;
mod hud;
mod input;
mod net;
mod scene;
mod settings;
mod signals;

use bevy::{app::AppExit, prelude::*, window::PrimaryWindow};
use sim::{CarKind, Event, Mode, Phase, World as Course};

pub const SPACINGS: [(f32, &str); 3] = [(130.0, "light"), (80.0, "medium"), (50.0, "heavy")];

#[derive(Resource)]
pub struct Game {
    pub world: Course,
    pub seed: u64,
    pub density: usize,
    pub mode: Mode,
    pub car: CarKind,
    pub best: Option<f32>,
    pub bot: bool,
    pub paused: bool,
    /// In a multiplayer match without window focus: the car gets no input.
    pub away: bool,
    /// Short message in the middle of the screen, and seconds left to show it.
    pub message: (String, f32),
    /// Camera shake, 0..1.
    pub shake: f32,
    pub scraping: f32,
    pub effects: Effects,
    /// Things for the scene to throw into the air, consumed every frame.
    pub bursts: Vec<Burst>,
    pub kick_id: u32,
    pub kick: f32,
    leftover: f32,
}

impl Game {
    fn restart(&mut self) {
        self.world = Course::with_mode(self.seed, SPACINGS[self.density].0, self.mode)
            .with_car(self.car);
        self.message = (String::new(), 0.0);
        self.leftover = 0.0;
    }

    fn say(&mut self, text: impl Into<String>, seconds: f32) {
        self.message = (text.into(), seconds);
    }

    fn jolt(&mut self, size: f32) {
        self.kick_id = self.kick_id.wrapping_add(1);
        self.kick = size;
        self.shake = self.shake.max(size);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Burst {
    BallHit(f32),
    BallTraffic,
    Crash,
    Bump,
    Holed,
}

/// Motion blur and speed lines, for comfort.
#[derive(Clone, Copy, PartialEq)]
pub enum Effects {
    Full,
    Reduced,
    Off,
}

impl Effects {
    pub fn strength(self) -> f32 {
        match self {
            Effects::Full => 1.0,
            Effects::Reduced => 0.4,
            Effects::Off => 0.0,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Effects::Full => "full",
            Effects::Reduced => "reduced",
            Effects::Off => "off",
        }
    }
}

#[derive(Resource)]
struct Screenshots(Option<String>);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let screenshots = args
        .iter()
        .position(|a| a == "--screenshots")
        .and_then(|i| args.get(i + 1).cloned());
    let mode = if args.iter().any(|a| a == "--race") { Mode::Race } else { Mode::Golf };
    let auto = net::Auto::new(&args);
    let car = args
        .iter()
        .position(|a| a == "--car")
        .and_then(|i| args.get(i + 1)?.parse().ok())
        .map_or(CarKind::default(), CarKind::from_index);
    let bot = screenshots.is_some() || args.iter().any(|a| a == "--bot");

    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Zoomer".into(),
                        resolution: (1600, 900).into(),
                        focused: !auto.on,
                        ..default()
                    }),
                    ..default()
                })
                // SDL must be the only library that opens the wheel.
                .disable::<bevy::gilrs::GilrsPlugin>(),
        )
        .insert_resource(Game {
            world: Course::with_mode(1, SPACINGS[1].0, mode).with_car(car),
            seed: 1,
            density: 1,
            mode,
            car,
            best: None,
            bot,
            paused: false,
            away: false,
            message: (String::new(), 0.0),
            shake: 0.0,
            scraping: 0.0,
            effects: Effects::Full,
            bursts: Vec::new(),
            kick_id: 0,
            kick: 0.0,
            leftover: 0.0,
        })
        .init_state::<settings::Screen>()
        .init_resource::<settings::Settings>()
        .insert_resource(input::Controls::new(screenshots.is_none() && !auto.on))
        .insert_resource(Screenshots(screenshots))
        .insert_resource(auto)
        .add_plugins((art::plugin, audio::plugin, scene::plugin, hud::plugin, net::plugin, signals::plugin))
        .add_systems(
            Update,
            (menu_keys, input::read, advance, input::feedback)
                .chain()
                .after(net::Receive)
                .before(scene::Draw),
        )
        .add_systems(Update, take_screenshots)
        .run();
}

fn menu_keys(
    keys: Res<ButtonInput<KeyCode>>,
    window: Query<&Window, With<PrimaryWindow>>,
    shots: Res<Screenshots>,
    session: Res<net::Session>,
    mut game: ResMut<Game>,
    mut exit: MessageWriter<AppExit>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
    // The match belongs to everyone.
    let alone = session.status == net::Status::Offline;
    if alone && keys.just_pressed(KeyCode::KeyR) {
        game.restart();
    }
    if alone && keys.just_pressed(KeyCode::KeyN) {
        game.seed += 1;
        game.best = None;
        game.restart();
    }
    if alone && keys.just_pressed(KeyCode::KeyT) {
        game.density = (game.density + 1) % SPACINGS.len();
        game.best = None;
        game.restart();
    }
    if alone && keys.just_pressed(KeyCode::KeyM) {
        game.mode = if game.mode == Mode::Golf { Mode::Race } else { Mode::Golf };
        game.best = None;
        game.restart();
    }
    if alone && keys.just_pressed(KeyCode::KeyC) {
        game.car = CarKind::from_index((game.car.index() + 1) % CarKind::ALL.len() as u8);
        game.best = None;
        game.restart();
        let spec = game.car.spec();
        game.say(spec.name, 1.5);
    }
    if alone && keys.just_pressed(KeyCode::KeyB) {
        game.bot = !game.bot;
    }
    if keys.just_pressed(KeyCode::KeyE) {
        game.effects = match game.effects {
            Effects::Full => Effects::Reduced,
            Effects::Reduced => Effects::Off,
            Effects::Off => Effects::Full,
        };
    }
    // The bot keeps going in the background so it can be watched or captured.
    game.paused = shots.0.is_none() && !window.single().is_ok_and(|w| w.focused);
}

fn advance(
    time: Res<Time<Real>>,
    controls: Res<input::Controls>,
    mut online: ResMut<net::Online>,
    settings: Res<settings::Settings>,
    mut game: ResMut<Game>,
    mut forward: MessageWriter<audio::GameEvent>,
) {
    let game = &mut *game;
    // After a long hitch the game slows down instead of leaping ahead.
    let dt = time.delta_secs().min(0.05);
    game.message.1 -= dt;
    game.shake = (game.shake - dt * 3.0).max(0.0);
    game.scraping = (game.scraping - dt * 6.0).max(0.0);
    // In a match the server's clock decides, and nobody can pause.
    let frame = time.last_update().unwrap_or_else(std::time::Instant::now);
    let due = online.due(frame, game.world.tick);
    if due.is_some() {
        game.paused = false;
        game.leftover = 0.0;
    }
    if game.paused {
        return;
    }
    let due = due.unwrap_or_else(|| {
        game.leftover += dt;
        let steps = (game.leftover / sim::DT) as u32;
        game.leftover -= steps as f32 * sim::DT;
        net::Due { steps, steered: steps }
    });
    online.apply_knocks(&mut game.world);
    let mut events = Vec::new();
    let bot = game.bot.then(|| sim::bot::drive(&game.world));
    let drive = if game.away { sim::Input::default() } else { bot.unwrap_or(controls.drive) };
    for i in 0..due.steps {
        let before = events.len();
        let input = if i < due.steered { drive } else { sim::Input::default() };
        game.world.step(input, &mut events);
        online.stepped(&game.world, &events[before..]);
    }
    for event in events {
        forward.write(audio::GameEvent(event));
        match event {
            Event::Hit(speed) => {
                game.jolt((speed / 75.0).clamp(0.2, 1.0));
                game.bursts.push(Burst::BallHit(speed));
                game.say(settings.units.speed(speed), 1.0);
            }
            Event::Passed => game.say("PASSED THE BALL  +1 stroke", 1.8),
            Event::BallTraffic(force) if force > 8.0 => {
                game.bursts.push(Burst::BallTraffic);
                game.say("BALL HIT TRAFFIC", 0.9);
            }
            Event::TooFast => game.say("TOO FAST FOR THE HOLE", 1.5),
            Event::Crash => {
                game.jolt(1.0);
                game.bursts.push(Burst::Crash);
                game.say("CRASH", 0.9);
            }
            Event::Bump(speed) => {
                game.jolt((speed / 40.0).clamp(0.15, 0.6));
                game.scraping = 1.0;
                game.bursts.push(Burst::Bump);
            }
            Event::Rammed(speed) => {
                game.jolt((speed / 60.0).clamp(0.2, 0.8));
                game.bursts.push(Burst::Bump);
            }
            Event::Scrape => game.scraping = 1.0,
            Event::StyleStroke => game.say("STYLE!  -1 stroke", 1.8),
            Event::Holed | Event::Finished => {
                let score = game.world.score();
                let record = game.best.is_none_or(|b| score < b);
                if record && !game.bot {
                    game.best = Some(score);
                }
                game.jolt(0.5);
                game.bursts.push(Burst::Holed);
            }
            _ => {}
        }
    }
    debug_assert!(
        game.world.phase != Phase::Done || game.mode == Mode::Race || game.world.strokes > 0
    );
}

fn take_screenshots(
    mut commands: Commands,
    shots: Res<Screenshots>,
    game: Res<Game>,
    time: Res<Time<Real>>,
    mut taken: Local<usize>,
    mut last: Local<f32>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    const COUNT: usize = 6;
    let Some(dir) = &shots.0 else { return };
    let now = time.elapsed_secs();
    if *taken < COUNT {
        // Catch the car lined up with the ball, when there is most to see.
        let w = &game.world;
        let aligned = w.mode == Mode::Race && now > 6.0 && now - *last > 5.0
            || (w.ball.pos.x - w.car.x).abs() < 1.2
            && (8.0..70.0).contains(&(w.ball.pos.s - w.car.s));
        let ram = w.knocks.last().is_some_and(|k| (0.25..0.6).contains(&(w.time - k.time)));
        if now - *last > 1.0 && (ram || aligned || now > 40.0) {
            *last = now;
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("{dir}/shot{}.png", *taken)));
            *taken += 1;
        }
    } else if now > *last + 4.0 {
        exit.write(AppExit::Success);
    }
}
