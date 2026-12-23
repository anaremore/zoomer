//! `--postcards LIST --into DIR` takes the pictures and clips that a list asks for, such as those of
//! the README in `scripts/pictures.txt`. `--only NAME` takes one, or all whose names begin like that.
//! Time goes by in even steps here, so nothing depends on how fast the computer is.
//!
//! A line is a name and then what differs from the usual:
//! - `race`, `rain`, `hud` (everything on the glass), `calm` (less motion blur),
//!   `talk` (with what people say) and `brutal` (the damage of that name)
//! - `road=1 seed=7 traffic=1 car=0 driver=0 wear=gold,flames view=2`: as in the switches of the game
//! - `any`: on the putting course, any car instead of the golf cart
//! - `at=900`: where on the road it begins, in meters. Without it the car stands on the grid.
//! - `after=6`: seconds to drive before the picture, and `clip=3`: seconds of film instead of one picture
//! - `from=X,Y,S,X,Y,S,WIDE`: where the camera is, how far right of the car, up and ahead of it, what it
//!   looks at, and how wide it sees. `to=` is where it is at the end of a clip.
//! - `spot=X,Y,S,X,Y,S,WIDE`: the same for a camera that stays where it is, across and along the road
//! - `sees=drift|cut|crash|holed`: people hear of that half a second after the picture or clip begins
//! - `empty`: nobody stands beside the road, to see what they cost
//! - `ball=60`: puts the ball that far ahead at the start
//! - `x=-1.8`: how far right of the middle of the road the car stays
//! - `slide=0.6`: the car goes sideways, by that much
//! - `hole=6`: on the putting course, which hole. `stand=X,S,YAW` holds the car there, `lie=X,S` the ball:
//!   across, and along from the beginning of the hole. `afoot=X,S` has the player jog there, on the spot
//! - `drive=X,S,YAW,SPEED` and `roll=X,S,ACROSS,ALONG`: sends the car or the ball off from there as the clip
//!   begins. Nobody is at the wheel then.
//! - `rival`: another player does what `drive` and `roll` say, and we look on
//! - `time=300`: no picture, but with `--time` how long that many frames take there
//! - `hurt=engine=90,left=60`: what is broken from the start, as in the switch, and `struck=` what breaks a
//!   quarter of a second into the clip. The bot gets out and repairs what it can't drive with
//! - `act=intro|doom|stroll`: the introduction, a deadly crash, or a walk

use std::{str::FromStr, time::Duration};

use bevy::{app::AppExit, prelude::*, render::view::screenshot::save_to_disk, time::TimeUpdateStrategy};
use sim::{CarKind, Event, Forecast, Harm, Life, Mode, Road};

use crate::{
    Game, MatchSetup,
    audio::GameEvent,
    hud::Hud,
    net::{Remote, Session},
    offscreen::Canvas,
    people::cast,
    scene::Still,
    settings::{Settings, View},
    shop,
    stroll::Actor,
    timing,
};

const RATE: u32 = 60;
/// A clip has every third frame.
const EVERY: u32 = 3;

#[derive(Clone, Default)]
struct Card {
    name: String,
    race: bool,
    rain: bool,
    hud: bool,
    calm: bool,
    any: bool,
    empty: bool,
    talk: bool,
    brutal: bool,
    road: u8,
    seed: u64,
    traffic: usize,
    car: u8,
    driver: usize,
    wear: String,
    view: i32,
    at: f32,
    after: f32,
    clip: f32,
    from: Option<[f32; 7]>,
    to: Option<[f32; 7]>,
    spot: Option<[f32; 7]>,
    sees: String,
    ball: f32,
    x: Option<f32>,
    slide: f32,
    hole: usize,
    stand: Option<[f32; 3]>,
    lie: Option<[f32; 2]>,
    afoot: Option<[f32; 2]>,
    drive: Option<[f32; 4]>,
    roll: Option<[f32; 4]>,
    rival: bool,
    time: u32,
    act: String,
    hurt: sim::Damage,
    struck: Option<sim::Damage>,
}

impl Card {
    fn read(line: &str) -> Result<Self, String> {
        fn number<T: FromStr>(text: &str) -> Result<T, String> {
            text.parse().map_err(|_| format!("{text:?} is no number that fits"))
        }
        fn numbers<const N: usize>(text: &str) -> Result<Option<[f32; N]>, String> {
            let numbers = text.split(',').map(number).collect::<Result<Vec<f32>, _>>()?;
            numbers.try_into().map(Some).map_err(|_| format!("{text:?} has to be {N} numbers"))
        }
        let mut words = line.split_whitespace();
        let name = words.next().unwrap_or_default().to_string();
        let mut c = Self { name, seed: 7, traffic: 1, after: 6.0, ..Self::default() };
        for word in words {
            let (what, value) = word.split_once('=').unwrap_or((word, ""));
            match what {
                "race" => c.race = true,
                "rain" => c.rain = true,
                "hud" => c.hud = true,
                "rival" => c.rival = true,
                "calm" => c.calm = true,
                "any" => c.any = true,
                "empty" => c.empty = true,
                "talk" => c.talk = true,
                "brutal" => c.brutal = true,
                "road" => c.road = number(value)?,
                "seed" => c.seed = number(value)?,
                "traffic" => c.traffic = number(value)?,
                "car" => c.car = number(value)?,
                "driver" => c.driver = number(value)?,
                "wear" => c.wear = value.replace(',', " "),
                "view" => c.view = number(value)?,
                "at" => c.at = number(value)?,
                "after" => c.after = number(value)?,
                "clip" => c.clip = number(value)?,
                "from" => c.from = numbers(value)?,
                "spot" => c.spot = numbers(value)?,
                "sees" => c.sees = value.into(),
                "to" => c.to = numbers(value)?,
                "ball" => c.ball = number(value)?,
                "x" => c.x = Some(number(value)?),
                "slide" => c.slide = number(value)?,
                "hole" => c.hole = number(value)?,
                "stand" => c.stand = numbers(value)?,
                "lie" => c.lie = numbers(value)?,
                "afoot" => c.afoot = numbers(value)?,
                "drive" => c.drive = numbers(value)?,
                "roll" => c.roll = numbers(value)?,
                "time" => c.time = number(value)?,
                "act" => c.act = value.into(),
                "hurt" => c.hurt = crate::wear::parse(value),
                "struck" => c.struck = Some(crate::wear::parse(value)),
                _ => return Err(format!("{}: what is {word:?}?", c.name)),
            }
        }
        Ok(c)
    }
}

#[derive(Resource)]
struct Rack {
    folder: String,
    cards: Vec<Card>,
    /// Which one is being taken, and how many frames it has had.
    now: usize,
    frame: u32,
    /// Told when it changes, to find the second at which a clip should begin.
    life: Life,
    /// The game as another player has it.
    rival: Option<sim::World>,
}

pub fn plugin(app: &mut App, list: &str, folder: String, only: &str) {
    let text = std::fs::read_to_string(list).unwrap_or_else(|e| panic!("Could not read {list}: {e}"));
    let lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && l.starts_with(only));
    let cards = lines.map(Card::read).collect::<Result<Vec<_>, _>>().unwrap_or_else(|e| panic!("{list}: {e}"));
    if let Err(e) = std::fs::create_dir_all(&folder) {
        eprintln!("Could not create {folder}: {e}");
    }
    app.insert_resource(Rack { folder, cards, now: 0, frame: 0, life: Life::Alive, rival: None })
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1) / RATE))
        .add_systems(First, take)
        .add_systems(Update, people)
        .add_systems(Update, guest.after(crate::net::Receive).before(crate::scene::Draw))
        .add_systems(PostUpdate, clear.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate));
}

/// Hides those beside the road if the card says so.
fn people(rack: Res<Rack>, mut all: Query<&mut Visibility, With<crate::crowd::Stand>>) {
    let hides = rack.cards.get(rack.now).is_some_and(|c| c.empty);
    for mut it in &mut all {
        it.set_if_neq(if hides { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// The other player, whom the connection would have cleared away.
fn guest(rack: Res<Rack>, mut session: ResMut<Session>, mut game: ResMut<Game>) {
    if let Some(theirs) = &rack.rival {
        session.status = crate::net::Status::Playing;
        session.remotes = vec![seen(theirs)];
        let mut ball = sim::Guest::new(1);
        ball.ball = theirs.ball;
        game.world.guests = vec![ball];
    }
}

fn take(
    mut commands: Commands,
    mut rack: ResMut<Rack>,
    mut game: ResMut<Game>,
    mut settings: ResMut<Settings>,
    mut still: ResMut<Still>,
    canvas: Res<Canvas>,
    mut exit: MessageWriter<AppExit>,
    mut events: MessageWriter<GameEvent>,
) {
    let rack = &mut *rack;
    let frame = rack.frame;
    rack.frame += 1;
    let Some(card) = rack.cards.get(rack.now) else {
        // The last pictures are still being written.
        if frame > 240 {
            exit.write(AppExit::Success);
        }
        return;
    };
    if frame == 0 {
        settings.car = CarKind::from_index(card.car);
        settings.driver = cast::look(card.driver);
        settings.wear = default();
        settings.view = View::Chase.step(card.view);
        settings.effects = if card.calm { crate::Effects::Reduced } else { crate::Effects::Full };
        (settings.commentator, settings.drivers_talk) = (card.talk, card.talk);
        let mut outfit = settings.outfit();
        card.wear.split_whitespace().filter_map(shop::find).for_each(|i| outfit.put_on(i));
        settings.set_outfit(outfit);
        let setup = MatchSetup {
            mode: if card.race { Mode::Race } else { Mode::Golf },
            road: Road::from_index(card.road),
            seed: card.seed,
            density: card.traffic,
            harm: if card.brutal { Harm::Brutal } else { Harm::Normal },
            weather: if card.rain { Forecast::Rain } else { Forecast::Clear },
            carts: !card.any,
            ..default()
        };
        game.adrift = false;
        game.at = (card.at > 0.0).then_some(card.at);
        game.begin(setup, settings.car, true);
        // Crashes behind the menus have no replay.
        game.backdrop = card.act.is_empty();
        if card.at > 0.0 {
            game.world.car.speed = 40.0;
        }
        game.world.car.damage = card.hurt;
        if card.ball > 0.0 {
            game.world.drop_ball(card.ball);
        }
        game.actor = match &*card.act {
            "doom" => Some(Actor::doomed()),
            "stroll" => Some(Actor::default()),
            _ => None,
        };
        if card.act == "intro" {
            game.world.show_intro();
        }
        if card.hole > 0 {
            game.world.phase = sim::Phase::Playing;
            game.world.go_to_hole(card.hole - 1, 0);
        }
    }
    let (begins, sent) = ((card.after * RATE as f32) as u32, card.drive.is_some() || card.roll.is_some());
    if card.rival {
        hold(card, &mut game.world);
        if frame == 0 {
            rack.rival = None;
        } else if frame == begins {
            let mut theirs = game.world.clone();
            send(card, &mut theirs);
            rack.rival = Some(theirs);
        }
        if let Some(theirs) = &mut rack.rival {
            for _ in 0..sim::TICK_RATE / RATE {
                theirs.step(sim::Input::default(), &mut Vec::new());
            }
        }
    } else if frame < begins || !sent {
        hold(card, &mut game.world);
    } else if frame == begins {
        (game.bot, game.adrift) = (false, true);
        send(card, &mut game.world);
    }
    let t = frame as f32 / RATE as f32;
    if game.world.life != rack.life {
        rack.life = game.world.life;
        println!("{} at {t:.1} s: {:?}", card.name, rack.life);
    }
    if card.slide != 0.0 {
        // Into it within a second, and it moves a little, as a slide does.
        let car = &mut game.world.car;
        car.drift = card.slide * (t.min(1.0) + 0.12 * (t * 2.3).sin());
        car.wheelspin = 1.0;
        car.steered = -car.drift * 0.8;
    }
    if let Some(x) = card.x {
        let car = &mut game.world.car;
        car.x += (x - car.x) * if frame == 0 { 1.0 } else { 0.08 };
    }
    if let Some(struck) = card.struck.filter(|_| frame == begins + RATE / 4) {
        game.world.car.damage = game.world.car.damage.worse_of(&struck);
    }
    if frame == begins + RATE / 2 {
        let event = match card.sees.as_str() {
            "drift" => Some(Event::Drift(3.0, 800.0)),
            "cut" => Some(Event::CutUp(0.2, true, 150.0)),
            "crash" => Some(Event::Crash),
            "holed" => Some(Event::Holed),
            _ => None,
        };
        if let Some(event) = event {
            events.write(GameEvent(event));
        }
    }
    still.0 = card.spot.or(card.from.map(|from| {
        let part = ((t - card.after) / card.clip.max(0.01)).clamp(0.0, 1.0);
        let to = card.to.unwrap_or(from);
        let [x, y, s, to_x, to_y, to_s, wide]: [f32; 7] = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * part);
        let car = &game.world.car;
        [car.x + x, y, car.s + s, car.x + to_x, to_y, car.s + to_s, wide]
    }));
    if card.time > 0 {
        // Out of the window first, which has to happen only once.
        if frame == 1 && rack.now == 0 {
            timing::run_free();
        } else if frame == begins {
            // How long the robot thinks is not what players wait for.
            (game.bot, game.adrift) = (false, true);
            timing::restart();
        } else if frame == begins + card.time {
            println!("---- {}", card.name);
            timing::report();
            (rack.now, rack.frame) = (rack.now + 1, 0);
        }
        return;
    }
    let ends = begins + (card.clip * RATE as f32) as u32;
    if (begins..=ends).contains(&frame) && (frame - begins) % EVERY == 0 {
        let name = match card.clip {
            0.0 => format!("{}/{}.png", rack.folder, card.name),
            _ => format!("{}/{}-{:03}.png", rack.folder, card.name, (frame - begins) / EVERY),
        };
        commands.spawn(canvas.shot()).observe(save_to_disk(name));
    }
    // One more, as the HUD is only cleared for the card of this frame.
    if frame > ends {
        (rack.now, rack.frame) = (rack.now + 1, 0);
    }
}

/// Keeps the car and the ball where a card wants them on the putting course.
fn hold(card: &Card, w: &mut sim::World) {
    let Some(hole) = w.putt.as_ref().map(|round| round.map()) else { return };
    if let Some([x, s, yaw]) = card.stand {
        // Or there are lines as if it were fast.
        w.boost = 0.0;
        w.car = sim::Car::new(w.car.kind);
        (w.car.x, w.car.s, w.car.yaw) = (x, hole.from + s, yaw);
        // Over a pit it hangs in the air, as in the middle of a jump.
        let over = hole.pits.iter().any(|p| p.has(x, hole.from + s));
        w.car.fall.y = if over { 2.8 } else { hole.floor(x, hole.from + s) };
    }
    if let Some([x, s]) = card.lie {
        let s = hole.from + s;
        w.ball.pos = sim::Vec3 { x, y: hole.floor(x, s) + sim::BALL_RADIUS, s };
        w.ball.vel = sim::Vec3 { x: 0.0, y: 0.0, s: 0.0 };
    }
    if let Some([x, s]) = card.afoot {
        let s = hole.from + s;
        w.foot = Some(sim::Walker { y: hole.floor(x, s), vs: 4.5, ..sim::Walker::at(x, s, 0.0) });
    }
}

/// A player as the others get to see them: nobody is told how high their car is.
fn seen(w: &sim::World) -> Remote {
    Remote {
        id: 1,
        slot: 1,
        kind: w.car.kind,
        car: sim::Vec3 { x: w.car.x, y: 0.0, s: w.car.s },
        car_speed: w.car.speed,
        yaw: w.car.yaw,
        lean: w.car.balance().lean,
        pitch: w.car.balance().pitch,
        crashed: w.crashed > 0.0,
        ball: w.ball.pos,
        ball_speed: w.ball.vel.x.hypot(w.ball.vel.s),
        ..Remote::default()
    }
}

/// Sends the car and the ball off, if the card says so.
fn send(card: &Card, w: &mut sim::World) {
    let Some(hole) = w.putt.as_ref().map(|round| round.map()) else { return };
    if let Some([x, s, yaw, speed]) = card.drive {
        let s = hole.from + s;
        w.car = sim::Car::new(w.car.kind);
        (w.car.x, w.car.s, w.car.yaw, w.car.speed, w.car.fall.y) = (x, s, yaw, speed, hole.floor(x, s));
    }
    if let Some([x, s, vx, vs]) = card.roll {
        let s = hole.from + s;
        w.ball = sim::Ball {
            pos: sim::Vec3 { x, y: hole.floor(x, s) + sim::BALL_RADIUS, s },
            vel: sim::Vec3 { x: vx, y: 0.0, s: vs },
            ..sim::Ball::default()
        };
    }
}

/// Nothing on the glass, where a picture is about the road.
fn clear(rack: Res<Rack>, mut hud: Query<&mut Visibility, With<Hud>>) {
    if rack.cards.get(rack.now).is_some_and(|c| !c.hud) {
        hud.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    }
}
