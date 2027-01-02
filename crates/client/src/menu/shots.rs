//! `--menu-shots <dir>`: a scripted player that walks through every menu with
//! pretend keys and clicks, checks where it ends up, and saves pictures.
//! Exits with an error if anything is not as expected.

use bevy::{
    diagnostic::FrameCount,
    app::AppExit,
    input::{
        ButtonState,
        keyboard::{Key as Logical, KeyboardInput},
        mouse::MouseButtonInput,
    },
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
    ui::UiGlobalTransform,
    window::PrimaryWindow,
};
use std::time::Duration;
use protocol::{Class, Tune};
use sim::{CarKind, Mode, Phase, Tires};

use super::{Id, Knob, Menu, Page, Spot, Tab, fake, goods::Filter};
use crate::{
    Game,
    binds::{Action, Press},
    boards::Boards,
    chat::Chat,
    friends::{Friends, book::Bond},
    input::{Controls, Device, pad},
    net::{Request, Runner, Session, Status},
    people::{
        Slot,
        barks::{Barks, Moment, Who},
        cast,
    },
    settings::{Screen, Settings},
    shop::{self, Aisle},
    update::{Offer, Step as Update, Updates},
    voice::Voice,
};

/// As long as they get.
const WELCOME: &str =
    "Tuesdays are for races. Be kind, wave at the bus, and mind the hole on the left after the last bend.";

/// Noon on 25 December 2026, in seconds since 1970.
const FRIDAY: u64 = 1_798_200_000;
const DAY: u64 = 24 * 60 * 60;

enum Step {
    Wait(f32),
    Key(KeyCode),
    /// A button of a gamepad.
    Pad(usize),
    Type(&'static str),
    /// Click an item, this far across its slider or itself.
    Click(Id, f32),
    Release,
    Shot(&'static str),
    Do(fn(&mut World)),
    Check(&'static str, fn(&World) -> bool),
}
use Step::*;

/// Pictures a second, by a clock of our own: the same walk has the same pictures on every computer, however
/// slow it is, and doesn't wait for anybody.
const RATE: u32 = 30;
/// Before each picture that clock stands still for so many frames of at least this length, until files and the programs of the graphics
/// card are there too.
const SETTLES: u32 = 6;
const PAUSE: Duration = Duration::from_millis(12);

#[derive(Resource)]
struct Script {
    folder: String,
    steps: std::vec::IntoIter<Step>,
    wait: f32,
    /// Frames to let pass as well, since a slow machine needs a few to react.
    frames: u32,
    failures: usize,
    /// A picture that is about to be taken, and for how many frames the clock still stands for it.
    still: Option<(&'static str, u32)>,
    /// Whether this frame is drawn. The others would only keep the graphics card busy.
    drawn: bool,
}

pub fn add(app: &mut App, folder: String) {
    if let Err(e) = std::fs::create_dir_all(&folder) {
        eprintln!("Could not create {folder}: {e}");
    }
    // In parts, which can run at the same time. "rest" is all of them but mini golf.
    let part = std::env::args().skip_while(|a| a != "--menu-part").nth(1);
    let wished = |name| match &part {
        None => !matches!(name, "courses" | "logo"),
        Some(some) => some.split(',').any(|p| p == name || p == "rest" && !matches!(name, "courses" | "logo" | "putt")),
    };
    const PARTS: [(&str, fn() -> Vec<Step>); 16] = [
        ("solo", solo),
        ("pages", pages),
        ("ends", ends),
        ("today", today),
        ("courses", courses),
        ("logo", logo),
        ("putt", mini_golf),
        ("cut-up", cut_up),
        ("getaway", getaway),
        ("party", party_night),
        ("downhill", downhill),
        ("tuning", tuning),
        ("wheel", color_wheel),
        ("signal", signals),
        ("six", six),
        ("dirt", dirt),
    ];
    let mut steps: Vec<Step> = PARTS.iter().filter(|(name, _)| wished(name)).flat_map(|(_, steps)| steps()).collect();
    assert!(!steps.is_empty(), "the menus have no such part");
    // Pictures don't depend on the date.
    steps.insert(0, Do(|w| w.resource_mut::<Boards>().clock = Some(FRIDAY)));
    app.insert_resource(Script {
        folder,
        steps: steps.into_iter(),
        // Long enough for the bot to be up to speed among traffic.
        wait: 6.0,
        frames: 0,
        failures: 0,
        still: None,
        drawn: true,
    })
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
    .add_systems(First, (open_eye, run).chain())
    .add_systems(Last, close_eye);
}

/// How the name of the game comes in, 20 times a second, and then the menu as it stays.
fn logo() -> Vec<Step> {
    const NAMES: [&str; 18] = [
        "logo-00", "logo-01", "logo-02", "logo-03", "logo-04", "logo-05", "logo-06", "logo-07", "logo-08",
        "logo-09", "logo-10", "logo-11", "logo-12", "logo-13", "logo-14", "logo-15", "logo-16", "logo-17",
    ];
    let mut steps = vec![Do(|w| w.resource_mut::<crate::logo::Entrance>().hold(0.0)), Wait(0.1)];
    for name in NAMES {
        steps.extend([Shot(name), Do(|w| w.resource_mut::<crate::logo::Entrance>().step(0.05))]);
    }
    steps.extend([Wait(0.5), Shot("main")]);
    // It has to be readable over every sky, and may not cover what goes on there.
    fn over(w: &mut World, road: sim::Road) {
        w.resource_mut::<Settings>().solo = crate::MatchSetup { road, ..default() };
        w.resource_mut::<Game>().begin(crate::MatchSetup { road, ..default() }, CarKind::from_index(0), true);
    }
    steps.extend([
        Do(|w| over(w, sim::Road::MidnightSpiral)),
        Wait(5.0),
        Shot("over-spiral"),
        Do(|w| over(w, sim::Road::CoastBends)),
        Wait(5.0),
        Shot("over-bends"),
        Do(|w| over(w, sim::Road::BeachBoulevard)),
        Wait(5.0),
        Shot("over-beach"),
        Do(|w| over(w, sim::Road::QuarryDrop)),
        Wait(5.0),
        Shot("over-quarry"),
        Do(|w| update(w, offer(None))),
        Do(|w| fake::invites(w, fake::MIKA, "Tuesday drives")),
        Wait(0.5),
        Shot("with-notices"),
    ]);
    steps
}

/// What to press is written for a gamepad, or for the keyboard again.
fn gamepad(w: &mut World, there: bool) {
    let mut controls = w.resource_mut::<Controls>();
    controls.pad.name = there.then(|| "Gamepad".into());
    controls.device = if there { Device::Gamepad } else { Device::Keyboard };
}

/// The wheel to mix colors on: for a car, bought once, and for clothes, with the keyboard, the mouse and a gamepad.
fn color_wheel() -> Vec<Step> {
    use super::dial::Of;
    fn color(w: &World) -> u32 {
        w.resource::<Menu>().mixing.as_ref().map_or(0, |it| it.color)
    }
    fn hue(w: &World) -> f32 {
        w.resource::<Menu>().mixing.as_ref().map_or(-1.0, |it| it.mix.hue)
    }
    fn own(w: &World) -> bool {
        settings(w).has(shop::wheel())
    }
    const TAIL_LIGHTS: u32 = 0xF0202A;
    vec![
        // One of the plain paints is theirs already.
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            (s.style_points, s.bought, s.driver) = (5_000, vec!["mint".into()], cast::look(1));
        }),
        Click(Id::Shop, 0.5),
        Release,
        Do(|w| w.resource_mut::<Menu>().focus = Some(goods("color_wheel"))),
        Wait(1.0),
        Shot("wheel-list"),
        Key(KeyCode::Enter),
        Check("the wheel opens in place of the list", |w| w.resource::<Menu>().mixing.as_ref().is_some_and(|it| it.of == Of::Car) && focus(w) == Some(Id::Rim)),
        Click(Id::Rim, 0.92),
        Release,
        Check("a click on the rim takes that color", |w| (hue(w) - 90.0).abs() < 3.0),
        Click(Id::Rim, 0.6),
        Release,
        Check("one in the middle takes none", |w| (hue(w) - 90.0).abs() < 3.0),
        Key(KeyCode::ArrowRight),
        Key(KeyCode::ArrowRight),
        Check("the arrows go on from there", |w| (hue(w) - 100.0).abs() < 3.0),
        Pad(20),
        Check("and so do the paddles, which turn no page here", |w| (hue(w) - 95.0).abs() < 3.0 && page(w) == Some(Page::Shop)),
        Click(Id::Rim, 0.05),
        Release,
        Key(KeyCode::ArrowDown),
        Key(KeyCode::ArrowDown),
        Key(KeyCode::ArrowLeft),
        Key(KeyCode::ArrowLeft),
        Key(KeyCode::ArrowLeft),
        Check("down leads to how bright it is", |w| focus(w) == Some(Id::Bright)),
        Wait(1.0),
        Shot("wheel-car"),
        Key(KeyCode::ArrowDown),
        Type("F0202A"),
        Wait(1.0),
        Check("a red like tail lights becomes the nearest there is", |w| color(w) != TAIL_LIGHTS && protocol::dye::is_allowed(color(w))),
        Shot("wheel-taken"),
        Type("409AA4"),
        Wait(0.5),
        Check("any other code is what it says", |w| color(w) == 0x409AA4),
        Key(KeyCode::Enter),
        Key(KeyCode::Enter),
        Wait(1.0),
        Check("it asks before it takes points", |w| !own(w) && settings(w).style_points == 5_000 && focus(w) == Some(Id::PaintIt)),
        Shot("wheel-buy"),
        Key(KeyCode::Enter),
        Check("then it is theirs, for less what the mint has cost", |w| own(w) && settings(w).style_points == 250),
        Check("the car is painted, and the list is back", |w| settings(w).outfit().wear.mixed() == Some(0x409AA4) && focus(w) == Some(goods("color_wheel"))),
        Wait(1.0),
        Shot("wheel-yours"),
        Key(KeyCode::Enter),
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::PaintIt)),
        Key(KeyCode::Enter),
        Check("it comes off again", |w| settings(w).outfit().wear.mixed().is_none() && settings(w).style_points == 250),
        Key(KeyCode::Escape),
        Click(Id::OpenDriver, 0.5),
        Release,
        Click(Id::Tint(Slot::Top, 0), 0.5),
        Release,
        Check("clothes have the same wheel", |w| w.resource::<Menu>().mixing.as_ref().is_some_and(|it| it.of == Of::Cloth(Slot::Top, 0))),
        Click(Id::Chip(13), 0.5),
        Release,
        Check("a ready-made color is on at once", |w| settings(w).driver.pick(Slot::Top).colors[0] == 13),
        Wait(1.0),
        Shot("wheel-ready-made"),
        // From here on with a gamepad.
        Do(|w| gamepad(w, true)),
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Rim)),
        Pad(pad::RIGHT),
        Pad(pad::RIGHT),
        Pad(pad::RIGHT),
        Pad(pad::RIGHT),
        Pad(pad::DOWN),
        Pad(pad::RIGHT),
        Pad(pad::RIGHT),
        Wait(1.0),
        Shot("wheel-driver"),
        Pad(pad::DOWN),
        Pad(pad::DOWN),
        Pad(pad::A),
        Check("a gamepad gets letters for the code", |w| page(w) == Some(Page::Board)),
        Pad(pad::B),
        Check("and comes back to the wheel", |w| page(w) == Some(Page::Driver) && focus(w) == Some(Id::HexCode)),
        Pad(pad::DOWN),
        Pad(pad::A),
        Check("the shirt is dyed, and nothing is paid twice", |w| {
            let top = settings(w).driver.pick(Slot::Top);
            top.own[0].is_some_and(protocol::dye::is_allowed) && focus(w) == Some(Id::Tint(Slot::Top, 0)) && settings(w).style_points == 250
        }),
        Wait(1.0),
        Shot("wheel-dyed"),
        Pad(pad::RIGHT),
        Check("left and right still take ready-made ones", |w| settings(w).driver.pick(Slot::Top).own == [None; 2]),
        Pad(pad::B),
        Click(Id::Shop, 0.5),
        Release,
        Do(|w| w.resource_mut::<Menu>().focus = Some(goods("color_wheel"))),
        Pad(pad::A),
        Pad(pad::LEFT),
        Pad(pad::LEFT),
        Wait(1.0),
        Shot("wheel-car-gamepad"),
        Pad(pad::B),
        Pad(pad::B),
        Do(|w| gamepad(w, false)),
    ]
}

/// As if the server had said so of the round that just ended.
fn ranks(w: &mut World, week: u32, always: u32) {
    let verdict = protocol::Verdict::Counts { best: true, week: Some((week, 300)), always: Some((always, 1000)) };
    let mut boards = w.resource_mut::<Boards>();
    // The last one with the longest word there is for them.
    (boards.fate, boards.rode) = (crate::boards::Fate::Said(verdict), week > 100);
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

fn bound(w: &World, device: Device, action: Action) -> [Option<Press>; 2] {
    settings(w).bound(device, action)
}
/// Only this key, and no second one.
fn key(key: KeyCode) -> [Option<Press>; 2] {
    [Some(Press::Key(key)), None]
}

/// As if this player were saying something for a moment.
fn talks(w: &mut World, id: u8) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(1);
    w.resource_mut::<Voice>().pretend_talking(id, until);
}

/// The match that we play with others is over.
fn over_and_out(w: &mut World) {
    w.resource_mut::<Game>().world.phase = Phase::Done;
}

/// How good the connections in the lobby are, as if the server had said so.
fn connections(w: &mut World, all: &[(u8, protocol::Signal)]) {
    w.resource_mut::<Session>().signals = all.to_vec();
}

/// A match of this with everybody in the lobby.
fn plays(w: &mut World, setup: crate::MatchSetup) {
    w.resource_mut::<Session>().status = Status::Lobby;
    w.write_message(Request::SetSetup(setup));
    w.write_message(Request::Start);
}

/// On the road at once, and with something said below the strip.
fn talks_on_the_road(w: &mut World) {
    let mut game = w.resource_mut::<Game>();
    if game.intro().is_some() {
        game.world.skip_intro();
    }
    w.write_message(Request::Say(protocol::Say::Phrase(0)));
}

/// The bars in the lobby, and the strip on the road.
fn signals() -> Vec<Step> {
    use protocol::Signal::{Fair, Good, Poor};
    const ESC: Step = Key(KeyCode::Escape);
    // One after the other in the same match.
    const NEXT: Step = Wait(3.5);
    fn strip(w: &World) -> bool {
        w.resource::<crate::connection::Warning>().is_up()
    }
    vec![
        Do(|w| w.resource_mut::<Settings>().server = "golf.example.com".into()),
        Click(Id::Multiplayer, 0.5),
        Release,
        Click(Id::NewLobby, 0.5),
        Release,
        Click(Id::Create, 0.5),
        Release,
        Wait(1.2),
        Do(|w| {
            let bots = protocol::Bots { count: 1, skill: protocol::Skill::Normal };
            w.write_message(Request::SetBots(bots));
            connections(w, &[(0, Good), (1, Fair), (2, Poor { tens: 24 })]);
        }),
        Wait(0.3),
        Shot("room-signals"),
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Person(2))),
        Shot("room-signals-focus"),
        // The fullest row there can be.
        Do(|w| {
            connections(w, &[(0, Poor { tens: 24 }), (1, Poor { tens: 100 })]);
            let mut session = w.resource_mut::<Session>();
            let wide = session.room.iter_mut().flat_map(|r| &mut r.players).filter(|p| p.id == 1);
            wide.for_each(|p| (p.ready, p.wins) = (false, 88));
            let host = session.room.iter_mut().flat_map(|r| &mut r.players).filter(|p| p.id == 0);
            host.for_each(|p| p.name = "WWWWWWWWWWWWWWWW".into());
        }),
        Do(|w| talks(w, 1)),
        Shot("room-signals-wide"),
        // What they would like to play is still there in full.
        Do(|w| {
            let mut session = w.resource_mut::<Session>();
            for p in session.room.iter_mut().flat_map(|r| &mut r.players) {
                match p.id {
                    1 => (p.who, p.reading, p.suggests) = (None, true, Some(protocol::Event { mode: protocol::Mode::Getaway, road: sim::Road::MidnightSpiral.index() })),
                    2 => (p.wins, p.suggests) = (1, Some(protocol::Event { mode: protocol::Mode::Golf, road: sim::Road::LongDrive.index() })),
                    _ => {}
                }
            }
        }),
        Wait(0.3),
        Shot("room-signals-wishes"),
        Do(|w| {
            let mut session = w.resource_mut::<Session>();
            (session.reconnecting, session.error) = (true, Some("Connection lost. Reconnecting...".into()));
        }),
        Wait(0.3),
        Shot("room-reconnecting"),
        Do(|w| {
            let mut session = w.resource_mut::<Session>();
            (session.reconnecting, session.error) = (false, None);
        }),
        Do(|w| {
            connections(w, &[(0, Good), (1, Good), (2, Good)]);
            plays(w, crate::MatchSetup { mode: Mode::Golf, road: sim::Road::LongDrive, density: 1, ..default() });
        }),
        Wait(1.0),
        Do(talks_on_the_road),
        Wait(1.0),
        Check("nothing is said while all is well", |w| !strip(w)),
        Do(|w| connections(w, &[(0, Poor { tens: 24 }), (1, Good), (2, Poor { tens: 30 })])),
        Wait(0.5),
        Check("one's own connection comes first", strip),
        Shot("match-weak-own"),
        Do(|w| connections(w, &[(0, Good), (1, Poor { tens: 40 }), (2, Poor { tens: 24 })])),
        NEXT,
        Shot("match-weak-others"),
        Do(|w| w.resource_mut::<Session>().room.iter_mut().flat_map(|r| &mut r.players).filter(|p| p.id == 2).for_each(|p| p.connected = false)),
        Do(|w| connections(w, &[(0, Good), (1, Good)])),
        NEXT,
        Shot("match-lost-other"),
        Do(|w| w.resource_mut::<Session>().reconnecting = true),
        Wait(0.3),
        Shot("match-reconnecting"),
        Do(|w| {
            let mut session = w.resource_mut::<Session>();
            session.reconnecting = false;
            session.room.iter_mut().flat_map(|r| &mut r.players).for_each(|p| p.connected = true);
        }),
        Wait(1.0),
        Check("it stays long enough to be read", strip),
        NEXT,
        Check("and goes", |w| !strip(w)),
        Do(|w| connections(w, &[(0, Good), (1, Poor { tens: 40 }), (2, Good)])),
        Do(|w| plays(w, crate::MatchSetup { mode: Mode::Race, road: sim::Road::CoastBends, chase: true, ..default() })),
        Wait(1.0),
        Do(talks_on_the_road),
        Wait(2.0),
        Shot("getaway-weak"),
        Wait(6.0),
        Check("whoever stays weak is told about once", |w| !strip(w)),
        Do(|w| connections(w, &[])),
        Do(|w| plays(w, crate::MatchSetup { mode: Mode::Race, road: sim::Road::CutUp, ..default() })),
        Wait(1.0),
        Do(talks_on_the_road),
        Do(|w| connections(w, &[(1, Poor { tens: 40 })])),
        Wait(2.0),
        Shot("cut-up-weak"),
        Do(|w| connections(w, &[])),
        Do(|w| plays(w, crate::MatchSetup { mode: Mode::Golf, road: sim::Road::PuttPalace, ..default() })),
        Wait(1.0),
        Do(talks_on_the_road),
        Do(|w| connections(w, &[(1, Poor { tens: 40 })])),
        Wait(2.0),
        Check("but again when it gets bad anew", strip),
        Shot("putt-weak"),
        Do(|w| w.resource_mut::<Session>().status = Status::Lobby),
        Wait(0.5),
        ESC,
        ESC,
    ]
}

/// Six in a lobby, on the road, and at the end of it.
fn six() -> Vec<Step> {
    const ESC: Step = Key(KeyCode::Escape);
    const BOTS: protocol::Bots = protocol::Bots { count: 5, skill: protocol::Skill::Normal };
    vec![
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            (s.server, s.solo, s.rivals) = ("golf.example.com".into(), crate::MatchSetup { mode: Mode::Race, road: sim::Road::Downhill, ..default() }.tidy(), BOTS);
        }),
        // Back from the lobbies.
        ESC,
        Click(Id::Solo, 0.5),
        Release,
        Shot("six-setup"),
        ESC,
        Click(Id::Multiplayer, 0.5),
        Release,
        Click(Id::NewLobby, 0.5),
        Release,
        Click(Id::Create, 0.5),
        Release,
        Wait(1.2),
        Do(|w| {
            w.write_message(Request::SetSetup(crate::MatchSetup { mode: Mode::Race, road: sim::Road::CoastBends, ..default() }));
            w.write_message(Request::SetBots(BOTS));
        }),
        Wait(0.5),
        Check("there is room for six in a race", |w| w.resource::<Session>().room.as_ref().is_some_and(|r| r.seats == 6 && r.players.len() == 6)),
        Shot("six-room"),
        Do(|w| plays(w, crate::MatchSetup { mode: Mode::Race, road: sim::Road::CoastBends, ..default() })),
        Wait(1.0),
        Do(talks_on_the_road),
        Wait(2.0),
        Shot("six-race"),
        Do(over_and_out),
        Wait(2.0),
        Shot("six-results"),
        Do(|w| w.resource_mut::<Session>().status = Status::Lobby),
        Wait(0.5),
        ESC,
        ESC,
    ]
}

/// The motocross track: only for races, and everybody on the same bike.
fn dirt() -> Vec<Step> {
    const ESC: Step = Key(KeyCode::Escape);
    fn at(w: &World, road: sim::Road, mode: Mode) -> bool {
        (settings(w).solo.road, settings(w).solo.mode) == (road, mode)
    }
    fn lobby(w: &World) -> Option<&crate::net::Room> {
        w.resource::<Session>().room.as_ref()
    }
    vec![
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            (s.server, s.car) = ("golf.example.com".into(), CarKind::Coupe);
            s.solo = crate::MatchSetup { mode: Mode::Golf, road: sim::Road::FinalApproach, ..default() };
        }),
        ESC,
        Click(Id::Solo, 0.5),
        Release,
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Road)),
        Key(KeyCode::ArrowRight),
        Check("golf never leads to a dirt track", |w| at(w, sim::Road::LongDrive, Mode::Golf)),
        Do(|w| w.resource_mut::<Settings>().solo.mode = Mode::Race),
        Key(KeyCode::ArrowLeft),
        Check("but a race does", |w| at(w, sim::Road::BunkerHill, Mode::Race)),
        Wait(5.0),
        Shot("dirt-setup"),
        Key(KeyCode::ArrowLeft),
        Check("the oval is the one before it", |w| at(w, sim::Road::DivotDowns, Mode::Race)),
        Wait(5.0),
        Shot("dirt-oval"),
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Route)),
        Key(KeyCode::ArrowRight),
        Check("its other way round is over the jumps", |w| at(w, sim::Road::ShortGame, Mode::Race)),
        Wait(5.0),
        Shot("dirt-short"),
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Road)),
        Key(KeyCode::ArrowRight),
        Check("from there the next course is the next one too", |w| at(w, sim::Road::BunkerHill, Mode::Race)),
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Mode)),
        Key(KeyCode::ArrowLeft),
        Key(KeyCode::ArrowLeft),
        Check("with a ball one is somewhere else", |w| settings(w).solo.mode == Mode::Golf && !settings(w).solo.road.is_dirt() && settings(w).solo.density == 1),
        Do(|w| w.resource_mut::<Settings>().solo = crate::MatchSetup { mode: Mode::Race, road: sim::Road::BunkerHill, ..default() }),
        Click(Id::Events, 0.5),
        Release,
        Shot("dirt-events"),
        ESC,
        ESC,
        Click(Id::Multiplayer, 0.5),
        Release,
        Click(Id::NewLobby, 0.5),
        Release,
        Click(Id::Create, 0.5),
        Release,
        Wait(1.2),
        Do(|w| _ = w.write_message(Request::SetSetup(crate::MatchSetup { mode: Mode::Race, road: sim::Road::BunkerHill, ..default() }))),
        Wait(0.5),
        Check("a lobby can race there too", |w| lobby(w).is_some_and(|r| r.setup.road == sim::Road::BunkerHill && r.seats == 6)),
        Wait(3.0),
        Shot("dirt-room"),
        Do(|w| _ = w.write_message(Request::SetSetup(crate::MatchSetup { mode: Mode::Race, road: sim::Road::ShortGame, ..default() }))),
        Wait(0.5),
        Check("and over the jumps in any car", |w| lobby(w).is_some_and(|r| r.setup.road == sim::Road::ShortGame && r.seats == 6)),
        Wait(3.0),
        Shot("dirt-short-room"),
        Click(Id::OpenRules, 0.5),
        Release,
        Shot("dirt-rules"),
        ESC,
        ESC,
        ESC,
    ]
}

/// A thing in the shop.
fn goods(key: &str) -> Id {
    Id::Goods(shop::ITEMS.iter().position(|i| i.key == key).unwrap_or(usize::MAX))
}
fn has_on(w: &World, key: &str) -> bool {
    shop::find(key).is_some_and(|i| settings(w).outfit().has_on(i))
}
/// Brings something into view, as the mouse wheel does.
fn scroll_to(w: &mut World, key: &str) {
    let mut menu = w.resource_mut::<Menu>();
    let at = menu.stock.iter().position(|l| l.id() == Some(goods(key)));
    (menu.focus, menu.scroll) = (Some(Id::Aisle(menu.aisle)), at.unwrap_or(0).saturating_sub(3));
}
/// It is on the turntable or the stage, bought or not.
fn tries(w: &World, key: &str) -> bool {
    shop::find(key).is_some_and(|i| w.resource::<Menu>().dressed(settings(w)).has_on(i))
}

/// As if this had come of looking for a newer version.
fn update(w: &mut World, step: Update) {
    w.resource_mut::<Updates>().pretend(step);
}
fn version(text: &str) -> ::update::Version {
    ::update::Version::read(text).expect("a version")
}
/// As long as it gets.
fn offer(by_hand: Option<&'static str>) -> Update {
    let line = "Something new that takes a whole long line to say what it is good for, and then a bit more";
    let news = [line; 9].join("\n");
    Update::Out(Offer { version: version("10.20.30"), news: ::update::clean(&news), size: 64_123_456, by_hand })
}

fn friends(w: &World) -> &Friends {
    w.resource::<Friends>()
}
fn control(w: &mut World, down: bool) {
    let mut keys = w.resource_mut::<ButtonInput<KeyCode>>();
    if down { keys.press(KeyCode::ControlLeft) } else { keys.release(KeyCode::ControlLeft) }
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

/// What came of a round that ended just now.
struct End {
    mode: Mode,
    road: sim::Road,
    /// Seconds, and how much slower the best one before was.
    time: u32,
    before: Option<f32>,
    strokes: u32,
    style: [f32; 3],
    fate: crate::boards::Fate,
    /// Who is above us on the board, and by how many seconds.
    above: Option<(u32, &'static str, f32)>,
    prize: Option<CarKind>,
    tip: bool,
}

impl Default for End {
    fn default() -> Self {
        Self { mode: Mode::Race, road: sim::Road::LongDrive, time: 98, before: None, strokes: 0, style: [2300.0, 0.0, 1886.0], fate: default(), above: None, prize: None, tip: false }
    }
}

/// Plays the end of such a round, from the line on, as if it were this week's traffic.
fn ends_with(w: &mut World, end: End) {
    w.resource_mut::<Settings>().style_points = 40_620;
    let week = w.resource::<Boards>().layout();
    let car = settings(w).car;
    let mut g = w.resource_mut::<Game>();
    let setup = crate::MatchSetup { mode: end.mode, road: end.road, ..default() };
    match week {
        Some(week) => g.begin_week(setup, week, car, false),
        None => g.begin(setup, car, false),
    }
    g.world.skip_intro();
    // Or it would begin anew now.
    g.fixed_start = false;
    (g.world.car.s, g.world.car.speed) = (sim::COURSE_LENGTH - 2.0, 45.0);
    g.world.played = end.time * sim::TICK_RATE + 96;
    g.world.clock = g.world.played as f32 / sim::TICK_RATE as f32;
    g.world.strokes = end.strokes;
    g.world.style = end.style.iter().sum();
    g.tally = crate::finale::Tally { near: end.style[0], cut: end.style[1], drift: end.style[2], ..default() };
    if end.mode == Mode::Golf {
        g.world.ball.pos = sim::Vec3 { x: 1.0, y: sim::BALL_RADIUS, s: sim::COURSE_LENGTH - 3.0 };
        g.world.ball.vel = sim::Vec3 { x: 0.0, y: 0.0, s: 14.0 };
        g.world.car.s -= 12.0;
    }
    g.world.phase = Phase::Done;
    let ticks = crate::bests::ticks(&g.world);
    let steps = |seconds: f32| (seconds * sim::TICK_RATE as f32) as i32;
    g.mark = Some(crate::results::Mark { before: end.before.map(|by| ticks.saturating_add_signed(steps(by))), older: None });
    (g.prize, g.tip) = (end.prize, end.tip);
    let above = end.above.map(|(rank, name, by)| (rank, name.to_owned(), ticks.saturating_add_signed(-steps(by))));
    w.resource_mut::<Boards>().pretend_end(end.fate, above);
}

fn counts(best: bool, week: (u32, u32), always: (u32, u32)) -> crate::boards::Fate {
    crate::boards::Fate::Said(protocol::Verdict::Counts { best, week: Some(week), always: Some(always) })
}

/// Any text on the screen that runs over the edge of the screen, or of the box that it is in.
fn spilled(w: &World) -> Vec<String> {
    use bevy::{text::TextLayoutInfo, ui::ComputedUiRenderTargetInfo};
    type Seen<'a> = (Entity, &'a Text, &'a TextLayoutInfo, &'a ComputedNode, &'a UiGlobalTransform, &'a InheritedVisibility, &'a ComputedUiRenderTargetInfo);
    let Some(mut texts) = w.try_query::<Seen>() else { return vec![] };
    let mut found = Vec::new();
    for (entity, text, laid, node, at, seen, target) in texts.iter(w) {
        // On a key these are drawn so large that the line they stand in is higher than the key.
        if ["`", "'", "^", "\u{B4}", "\""].contains(&text.trim()) {
            continue;
        }
        // What is turned on purpose, like the ribbon of a badge, is left out.
        if text.trim().is_empty() || !seen.get() || node.size.x < 1.0 || at.matrix2.x_axis.y.abs() > 1e-3 {
            continue;
        }
        let corner = at.translation - node.size / 2.0;
        let words = Rect::from_corners(corner, corner + node.size.max(laid.size));
        let inside = |area: Rect| {
            let area = area.inflate(2.5);
            words.min.x >= area.min.x && words.max.x <= area.max.x && words.min.y >= area.min.y - 6.0 && words.max.y <= area.max.y + 6.0
        };
        let mut fine = inside(Rect::from_corners(Vec2::ZERO, target.physical_size().as_vec2()));
        let mut up = w.get::<ChildOf>(entity).map(|c| c.0);
        while let Some(e) = up {
            // Cut off on purpose.
            if w.get::<Node>(e).is_some_and(|n| n.overflow != Overflow::visible()) {
                fine = true;
                break;
            }
            let filled = w.get::<BackgroundColor>(e).is_some_and(|b| b.0.alpha() > 0.05);
            if filled && let (Some(node), Some(at)) = (w.get::<ComputedNode>(e), w.get::<UiGlobalTransform>(e)) {
                fine &= inside(Rect::from_center_size(at.translation, node.size));
            }
            up = w.get::<ChildOf>(e).map(|c| c.0);
        }
        if !fine {
            found.push(text.0.clone());
        }
    }
    // A button can stick out while its words don't.
    let Some(mut buttons) = w.try_query::<(Entity, &Spot, &ComputedNode, &UiGlobalTransform, &InheritedVisibility)>() else { return found };
    for (entity, spot, node, at, seen) in buttons.iter(w) {
        let Spot::Item(id) = spot else { continue };
        let (left, right) = (at.translation.x - node.size.x / 2.0, at.translation.x + node.size.x / 2.0);
        let mut up = w.get::<ChildOf>(entity).map(|c| c.0);
        while seen.get() && let Some(e) = up {
            if w.get::<Node>(e).is_some_and(|n| n.overflow != Overflow::visible()) {
                break;
            }
            let filled = w.get::<BackgroundColor>(e).is_some_and(|b| b.0.alpha() > 0.05);
            if filled && let (Some(node), Some(at)) = (w.get::<ComputedNode>(e), w.get::<UiGlobalTransform>(e)) {
                let half = node.size.x / 2.0 + 2.5;
                if left < at.translation.x - half || right > at.translation.x + half {
                    found.push(format!("the button {id:?}"));
                    break;
                }
            }
            up = w.get::<ChildOf>(e).map(|c| c.0);
        }
    }
    found
}

fn let_go(w: &mut World) {
    w.resource_mut::<Controls>().wheel.buttons.clear();
}

/// Done with as many holes as there are strokes for, and the next begins in 3 seconds.
fn putts(w: &mut World, strokes: &[u32]) {
    let world = &mut w.resource_mut::<Game>().world;
    let tick = world.tick;
    let Some(round) = &mut world.putt else { return };
    round.card = default();
    round.card[..strokes.len()].copy_from_slice(strokes);
    (round.hole, round.done, round.sunk) = (strokes.len() - 1, true, true);
    round.next = Some((strokes.len(), tick + 5 * sim::TICK_RATE));
    world.strokes = strokes.iter().sum();
}

/// So many seconds are left on this hole.
fn late(w: &mut World, seconds: u32) {
    let world = &mut w.resource_mut::<Game>().world;
    let now = world.tick;
    if let Some(round) = &mut world.putt {
        world.tick += round.map().limit();
        round.since = now + seconds * sim::TICK_RATE;
    }
}

/// So many seconds are left of a round of Getaway.
fn hurries(w: &mut World, seconds: u32) {
    w.resource_mut::<Game>().world.tick = sim::GO_TICK + sim::chase::ROUND - seconds * sim::TICK_RATE;
}

/// The round of Getaway is over, or goes on.
fn rounds_off(w: &mut World, how: Option<sim::chase::Ending>) {
    w.resource_mut::<Game>().world.chase.iter_mut().for_each(|chase| chase.ending = how);
}

/// On the last hole, with the ball about to drop.
fn drop_in(w: &mut World, strokes: &[u32; 9]) {
    let world = &mut w.resource_mut::<Game>().world;
    let tick = world.tick;
    let Some(round) = &mut world.putt else { return };
    (round.card, round.hole, round.since) = (*strokes, 8, tick);
    let (hole, cup) = (round.map(), round.map().cup);
    let floor = hole.floor(cup.0, cup.1 - 4.0);
    world.ball = sim::Ball { teed: false, ..sim::Ball::resting_at(cup.0, cup.1 - 4.0) };
    world.ball.pos.y = floor + sim::BALL_RADIUS;
    world.ball.vel = sim::Vec3 { x: 0.0, y: 0.0, s: 6.0 };
    (world.car.x, world.car.s) = (cup.0, cup.1 - 14.0);
}

/// The first start, news, and playing alone, with a look at the courses from its page.
fn solo() -> Vec<Step> {
    use KeyCode::{
        ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Enter, Escape,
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
        // The first time.
        Do(|w| {
            w.resource_scope(|w, mut menu: Mut<Menu>| menu.greet(&mut w.resource_mut::<Settings>()));
            w.resource_mut::<Menu>().focus = None;
            w.resource_mut::<NextState<Screen>>().set(Screen::Driver);
        }),
        Wait(1.0),
        Check("a stranger is asked for a name", |w| {
            page(w) == Some(Page::Hello) && focus(w) == Some(Id::Name) && settings(w).player_name.is_empty()
        }),
        Shot("hello-empty"),
        Click(Id::Meet, 0.2),
        Release,
        Check("nobody gets past without one", |w| {
            page(w) == Some(Page::Hello) && focus(w) == Some(Id::Name)
        }),
        Type("robin"),
        ENTER,
        Check("next is the plate", |w| focus(w) == Some(Id::Plate)),
        Click(Id::Meet, 0.2),
        Release,
        Check("which has to be filled in too", |w| focus(w) == Some(Id::Plate)),
        ESC,
        Check("and Escape is no way round it", |w| {
            page(w) == Some(Page::Hello) && focus(w) == Some(Id::Quit)
        }),
        Click(Id::Plate, 0.5),
        Release,
        Type("birdie"),
        ENTER,
        RIGHT,
        Check("then who to be", |w| settings(w).driver == cast::look(1)),
        Wait(1.0),
        Shot("hello"),
        DOWN,
        DOWN,
        ENTER,
        Wait(0.5),
        Check("and on to the main menu", |w| {
            let s = settings(w);
            page(w) == Some(Page::Main) && focus(w) == Some(Id::Solo) && s.introduced
                && s.player_name.eq_ignore_ascii_case("robin") && s.plate.text() == "BIRDIE"
        }),
        Do(|w| {
            let usual = Settings::default();
            let mut s = w.resource_mut::<Settings>();
            (s.player_name, s.plate, s.driver) = (usual.player_name, usual.plate, usual.driver);
        }),
        UP,
        Check("focus wraps to the bottom", |w| focus(w) == Some(Id::Quit)),
        DOWN,
        // A newer version of the game.
        Do(|w| update(w, offer(None))),
        Shot("main-update"),
        UP,
        Check("the main menu leads to it", |w| focus(w) == Some(Id::OpenUpdate)),
        Pad(pad::A),
        Check("and asks first", |w| page(w) == Some(Page::Update) && focus(w) == Some(Id::TakeUpdate)),
        Shot("update"),
        DOWN,
        ENTER,
        Check("not now is remembered, and the way stays", |w| {
            let u = w.resource::<Updates>();
            page(w) == Some(Page::Main) && settings(w).not_now == "10.20.30" && !u.asks(settings(w)) && u.short().is_some()
        }),
        Do(|w| update(w, Update::Getting(version("10.20.30"), 43))),
        Wait(0.3),
        Shot("main-update-getting"),
        Click(Id::OpenUpdate, 0.5),
        Release,
        Shot("update-getting"),
        Check("it can be left alone meanwhile", |w| focus(w) == Some(Id::Back)),
        Do(|w| update(w, Update::Ready(version("10.20.30")))),
        Wait(0.3),
        Shot("update-ready"),
        Do(|w| update(w, Update::Failed("The download didn't work: the file isn't the one that was signed.".into()))),
        Wait(0.3),
        Shot("update-failed"),
        Do(|w| update(w, offer(Some("The game can't change anything in the folder it is in, so please put the new one there by hand.")))),
        Wait(0.3),
        Shot("update-by-hand"),
        Do(|w| update(w, Update::Nothing)),
        Wait(0.3),
        Shot("update-nothing"),
        ESC,
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Solo)),
        // Solo.
        ENTER,
        Check("setup opens on Start", |w| {
            page(w) == Some(Page::Setup) && focus(w) == Some(Id::Start)
        }),
        Shot("setup-golf"),
        DOWN,
        ENTER,
        Check("the events are there for solo play too", |w| {
            page(w) == Some(Page::Events) && focus(w) == Some(Id::Event(protocol::Event { mode: protocol::Mode::Golf, road: 0 }))
        }),
        Shot("events-solo"),
        ESC,
        Check("and Esc leads back", |w| page(w) == Some(Page::Setup) && focus(w) == Some(Id::Events)),
        UP,
        UP,
        Check("over it is the way to tuning", |w| focus(w) == Some(Id::OpenTuning)),
        UP,
        Check("the gearbox is automatic until one asks", |w| focus(w) == Some(Id::Manual) && !settings(w).manual),
        RIGHT,
        Check("and can be a manual", |w| settings(w).manual),
        LEFT,
        UP,
        LEFT,
        Check("cars wrap around to a locked one, which can't be picked", |w| {
            let menu = w.resource::<Menu>();
            menu.car(settings(w)) == (CarKind::ShotCaller, true) && settings(w).car == CarKind::Coupe
        }),
        Wait(0.5),
        Shot("setup-locked"),
        LEFT,
        LEFT,
        LEFT,
        LEFT,
        LEFT,
        Check("the taxi is locked too", |w| w.resource::<Menu>().car(settings(w)) == (CarKind::Taxi, true)),
        LEFT,
        Shot("setup-price"),
        Do(|w| w.resource_mut::<Settings>().style_points = 12_000),
        ENTER,
        Check("nobody rides off with more than they can pay for", |w| !settings(w).owns(CarKind::Rocket) && settings(w).style_points == 12_000),
        LEFT,
        LEFT,
        ENTER,
        Check("a bike asks before it takes any points", |w| !settings(w).owns(CarKind::Cruiser)),
        Shot("setup-buy"),
        ENTER,
        Check("and is theirs then", |w| settings(w).car == CarKind::Cruiser && settings(w).style_points == 0),
        Do(|w| w.resource_mut::<Settings>().unlocked.clear()),
        LEFT,
        Check("past them comes the scooter", |w| settings(w).car == CarKind::Scooter),
        Check("the car on the road has not changed", |w| {
            game(w).world.car.kind == CarKind::Coupe
        }),
        UP,
        RIGHT,
        Wait(1.0),
        Check("it rains behind the menu", |w| {
            settings(w).solo.weather == sim::Forecast::Rain && game(w).world.weather == sim::Weather::Rain
        }),
        Shot("setup-rain"),
        RIGHT,
        RIGHT,
        Wait(1.0),
        Check("and is clear again", |w| game(w).world.weather == sim::Weather::Clear),
        UP,
        RIGHT,
        Check("damage is brutal", |w| settings(w).solo.harm == sim::Harm::Brutal),
        Check("nothing counts without a server", |w| w.resource::<Boards>().verdict(settings(w), false).is_err()),
        Do(|w| w.resource_mut::<Settings>().server = "golf.example.com".into()),
        Wait(0.2),
        Check("this week's traffic is the usual one, and counts", |w| {
            settings(w).weekly && w.resource::<Boards>().verdict(settings(w), false).is_ok()
        }),
        UP,
        RIGHT,
        Check("traffic of one's own does not count", |w| {
            !settings(w).weekly && w.resource::<Boards>().verdict(settings(w), false).is_err()
        }),
        Shot("setup-just-for-fun"),
        RIGHT,
        Check("pattern can be kept", |w| settings(w).same_traffic),
        UP,
        RIGHT,
        Check("traffic is heavy", |w| settings(w).solo.density == 2),
        RIGHT,
        Shot("setup-empty"),
        LEFT,
        UP,
        // Past mini golf.
        RIGHT,
        RIGHT,
        Check("mode is race", |w| settings(w).solo.mode == Mode::Race),
        UP,
        RIGHT,
        Check("the road bends", |w| settings(w).solo.road == sim::Road::from_index(1)),
        // It is laid out once somebody stays with it, in the background.
        Wait(3.5),
        Check("the course behind the menu is the chosen one", |w| {
            game(w).world.road == sim::Road::from_index(1) && game(w).world.mode == Mode::Race
        }),
        Wait(2.0),
        Shot("setup-race"),
        Wait(7.0),
        Shot("setup-town"),
        Wait(17.0),
        Shot("setup-finish"),
        RIGHT,
        // The one that takes longest to make, on the few cores that the menu leaves for it.
        Wait(10.0),
        Check("the third road goes through town by night", |w| {
            game(w).world.road == sim::Road::RoughSide
        }),
        Wait(5.0),
        Shot("setup-rough"),
        RIGHT,
        Wait(6.0),
        Check("the fourth goes up and down", |w| {
            game(w).world.road == sim::Road::MidnightSpiral
        }),
        Wait(5.0),
        Shot("setup-spiral-city"),
        Wait(7.0),
        Shot("setup-spiral-ramp"),
        Wait(9.0),
        Shot("setup-spiral-mountain"),
        RIGHT,
        Wait(3.5),
        Check("the beach is a course too", |w| game(w).world.road == sim::Road::BeachBoulevard),
        Wait(4.0),
        Shot("setup-beach"),
        Wait(8.0),
        Shot("setup-beach-cove"),
        LEFT,
        LEFT,
        LEFT,
        Check("and back to the bends", |w| settings(w).solo.road == sim::Road::from_index(1)),
        ESC,
    ]
}

/// All pages after that which have no part of their own.
fn pages() -> Vec<Step> {
    use KeyCode::{
        ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Backspace, BracketLeft, BracketRight, Delete, End, Enter,
        Escape, Home, KeyB, KeyF, KeyQ, KeyS, KeyT, Tab as TabKey,
    };
    const UP: Step = Key(ArrowUp);
    const DOWN: Step = Key(ArrowDown);
    const LEFT: Step = Key(ArrowLeft);
    const RIGHT: Step = Key(ArrowRight);
    const ENTER: Step = Key(Enter);
    const ESC: Step = Key(Escape);
    vec![
        // As the pages about playing alone leave it, which may not have been walked through.
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            s.server = "golf.example.com".into();
            s.car = CarKind::Scooter;
            (s.weekly, s.same_traffic) = (false, true);
            (s.solo.mode, s.solo.road, s.solo.density, s.solo.harm) = (Mode::Race, sim::Road::CoastBends, 2, sim::Harm::Brutal);
            w.resource_mut::<Menu>().focus = Some(Id::Solo);
        }),
        Wait(0.5),
        // Leaderboards. The drive of the day isn't in between: see `daily::OPEN`.
        Key(KeyS),
        Key(KeyS),
        Key(KeyS),
        ENTER,
        Check("the leaderboards open on what I play", |w| {
            let c = w.resource::<Boards>().choice;
            page(w) == Some(Page::Records) && focus(w) == Some(Id::Kind) && c.mode == Mode::Race && c.density == 2 && c.class == Class::of(settings(w).car.index())
        }),
        Shot("records-race"),
        RIGHT,
        Check("and those of matches are apart", |w| !w.resource::<Boards>().choice.solo),
        Shot("records-matches"),
        LEFT,
        Do(|w| w.resource_mut::<Boards>().choice.class = Class::Cars),
        Click(Id::Class, 0.95),
        Release,
        Check("motorcycles have a ranking of their own", |w| w.resource::<Boards>().choice.class == Class::Bikes),
        Wait(0.3),
        Shot("records-motorcycles"),
        Pad(pad::RIGHT),
        DOWN,
        Check("so has every vehicle, starting with one's own", |w| {
            focus(w) == Some(Id::Car) && w.resource::<Boards>().choice.class == Class::One(settings(w).car.index())
        }),
        // The longest name and every row there can be.
        Do(|w| {
            let mut boards = w.resource_mut::<Boards>();
            boards.choice = crate::boards::Choice { road: sim::Road::BeachBoulevard, ..boards.choice }.only(CarKind::ShotCaller);
        }),
        Wait(0.3),
        Shot("records-one-vehicle"),
        // The buttons of a wheel, on from the last one to the first.
        Pad(19),
        Check("a wheel steps through the vehicles", |w| w.resource::<Boards>().choice.class == Class::One(CarKind::GARAGE[0].index())),
        Do(|w| {
            let mut boards = w.resource_mut::<Boards>();
            boards.choice = crate::boards::Choice { road: sim::Road::from_index(1), class: Class::Cars, ..boards.choice };
        }),
        Click(Id::Crowd, 0.95),
        Release,
        Check("or only those of friends", |w| w.resource::<Boards>().choice.friends),
        Click(Id::Crowd, 0.95),
        Release,
        Click(Id::Density, 0.95),
        Release,
        Check("an empty road has a board too", |w| w.resource::<Boards>().choice.density == crate::NO_TRAFFIC),
        Shot("records-no-traffic"),
        Click(Id::Density, 0.95),
        Release,
        Click(Id::Density, 0.95),
        Release,
        Click(Id::Density, 0.95),
        Release,
        // The arrow to the left.
        Click(Id::Mode, 0.39),
        Release,
        Pad(pad::LEFT),
        Pad(pad::LEFT),
        Pad(pad::RIGHT),
        Check("a gamepad steps through the modes, and past the first one", |w| {
            let c = w.resource::<Boards>().choice;
            (c.road, c.mode) == (sim::Road::from_index(1), Mode::Golf)
        }),
        Click(Id::Record(2), 0.5),
        DOWN,
        DOWN,
        DOWN,
        DOWN,
        DOWN,
        DOWN,
        DOWN,
        Pad(pad::DOWN),
        // The dial of a wheel.
        Pad(21),
        Check("the board goes on past what is in view", |w| {
            focus(w) == Some(Id::Record(11)) && w.resource::<Menu>().scroll == 2
        }),
        Release,
        Shot("records-golf"),
        Click(Id::Record(3), 0.5),
        Release,
        Wait(4.5),
        Check("a round from the board can be watched, with no hands on the wheel", |w| {
            page(w).is_none() && game(w).is_watching() && game(w).hands_off && game(w).world.clock > 0.0
        }),
        Shot("records-watching"),
        ESC,
        Shot("records-pause"),
        Check("it can be paused", |w| page(w) == Some(Page::Pause) && game(w).paused),
        ESC,
        Do(|w| w.resource_mut::<Game>().world.phase = Phase::Done),
        Wait(0.8),
        ENTER,
        Wait(0.5),
        Check("and leads back to the same row", |w| {
            page(w) == Some(Page::Records) && focus(w) == Some(Id::Record(3)) && settings(w).style_points == 0
        }),
        Click(Id::DriveThis, 0.2),
        Release,
        Wait(1.0),
        Check("the same round can be driven", |w| {
            let (g, b) = (game(w), w.resource::<Boards>());
            page(w).is_none() && !g.is_watching() && g.week.is_some() && (g.road, g.mode, g.density) == (b.choice.road, b.choice.mode, b.choice.density)
        }),
        Shot("records-drive"),
        ESC,
        Click(Id::QuitToMenu, 0.5),
        Release,
        Wait(0.3),
        Click(Id::OpenBoards, 0.3),
        Release,
        Click(Id::When, 0.05),
        Release,
        Wait(0.4),
        Shot("records-older"),
        Do(|w| {
            let mut boards = w.resource_mut::<Boards>();
            (boards.choice.road, boards.choice.mode, boards.choice.class) = (sim::Road::from_index(1), Mode::Golf, Class::Cars);
        }),
        Click(Id::Mode, 0.95),
        Release,
        Check("mini golf has a board", |w| w.resource::<Boards>().query().board.is_valid() && w.resource::<Boards>().choice.road == sim::Road::PuttPalace),
        Wait(0.3),
        Shot("records-mini-golf"),
        Click(Id::Mode, 0.95),
        Release,
        Click(Id::Mode, 0.95),
        Release,
        Check("and so has Cut Up, after the races", |w| {
            let b = w.resource::<Boards>();
            focus(w) == Some(Id::Mode) && b.query().board.is_valid() && b.choice.road == sim::Road::CutUp && b.choice.before == sim::Road::from_index(1)
        }),
        Wait(0.3),
        Shot("records-cut-up"),
        // The button is only looked at: it would ask the real one.
        Do(|w| w.resource_mut::<Settings>().server.clear()),
        Wait(0.3),
        Shot("records-no-server"),
        Do(|w| w.resource_mut::<Settings>().server = "golf.example.com".into()),
        ESC,
        Check("back from the leaderboards", |w| focus(w) == Some(Id::OpenBoards)),
        // Friends.
        UP,
        ENTER,
        Check("whoever waits for an answer is the first of the friends", |w| {
            page(w) == Some(Page::Friends) && focus(w) == Some(Id::Pal(fake::SKIP.0))
        }),
        Shot("friends"),
        ENTER,
        Check("a request can be answered", |w| page(w) == Some(Page::Person) && focus(w) == Some(Id::SayYes)),
        Shot("friend-asks"),
        ENTER,
        Check("a yes makes a friend, and nothing dangerous has focus", |w| {
            friends(w).is_friend(fake::SKIP) && focus(w) == Some(Id::Back)
        }),
        Click(Id::Block, 0.2),
        Release,
        Check("blocking asks first", |w| !friends(w).is_blocked(fake::SKIP)),
        Shot("friend-block"),
        ENTER,
        Check("the second time does it", |w| friends(w).is_blocked(fake::SKIP)),
        Shot("friend-blocked"),
        ESC,
        Click(Id::OpenBlocked, 0.2),
        Release,
        Check("there is a list of those", |w| page(w) == Some(Page::Blocked) && focus(w) == Some(Id::Pal(fake::SKIP.0))),
        Shot("friends-blocked"),
        Pad(pad::A),
        Pad(pad::A),
        Check("a gamepad undoes it", |w| friends(w).bond(fake::SKIP).is_none()),
        ESC,
        ESC,
        Click(Id::Pal(fake::JO.0), 0.5),
        Release,
        Shot("friend-here"),
        // The dial of a wheel, once round.
        Pad(22),
        Pad(21),
        ESC,
        Check("back at the same friend", |w| page(w) == Some(Page::Friends) && focus(w) == Some(Id::Pal(fake::JO.0))),
        Click(Id::Pal(fake::WIDE.0), 0.5),
        Release,
        Shot("friend-wide"),
        ESC,
        Click(Id::CopyCode, 0.2),
        Release,
        Check("my code can be copied", |w| {
            Some(&w.resource::<Menu>().pocket) == friends(w).code().map(|c| c.to_string()).as_ref()
        }),
        Shot("friends-copied"),
        Click(Id::AddFriend, 0.2),
        Release,
        Check("adding begins with the code", |w| page(w) == Some(Page::AddFriend) && focus(w) == Some(Id::FriendCode)),
        Shot("friend-add"),
        Type("ben"),
        ENTER,
        Check("half a code is not one", |w| friends(w).problem.is_some()),
        Click(Id::Paste, 0.1),
        Release,
        Check("pasting leads on", |w| focus(w) == Some(Id::AskCode)),
        ENTER,
        Check("nobody can ask themselves", |w| friends(w).problem.is_some()),
        Shot("friend-add-wrong"),
        Click(Id::FriendCode, 0.5),
        Release,
        Do(|w| w.resource_mut::<Menu>().pocket = format!("  {}\n", fake::code(9))),
        Do(|w| control(w, true)),
        Key(KeyCode::KeyV),
        Do(|w| control(w, false)),
        Check("Ctrl and V paste too", |w| w.resource::<Menu>().friend_code == fake::code(9).to_string()),
        ENTER,
        Check("the question is asked", |w| {
            matches!(friends(w).bond(fake::code(9)), Some(Bond::Asked(_))) && w.resource::<Menu>().friend_code.is_empty()
        }),
        Shot("friend-add-done"),
        Pad(pad::A),
        Check("a code can be typed with a gamepad", |w| page(w) == Some(Page::Board)),
        ESC,
        ESC,
        Click(Id::Pal(fake::code(9).0), 0.5),
        Release,
        Click(Id::TakeBack, 0.2),
        Release,
        Check("and taken back", |w| friends(w).bond(fake::code(9)).is_none()),
        ESC,
        Click(Id::Hidden, 0.95),
        Release,
        Check("one can appear offline", |w| settings(w).hidden),
        Shot("friends-hidden"),
        Click(Id::Hidden, 0.95),
        Release,
        // As long as it gets.
        Do(|w| fake::invites(w, fake::WIDE, &"W".repeat(protocol::LOBBY_NAME_LENGTH))),
        Wait(0.3),
        Shot("friends-invited"),
        Click(Id::Pal(fake::WIDE.0), 0.5),
        Release,
        Check("an invitation comes first", |w| focus(w) == Some(Id::TakeInvitation)),
        Shot("friend-invites"),
        ENTER,
        Wait(1.4),
        Check("and leads into the lobby without its password", |w| {
            page(w) == Some(Page::Room) && w.resource::<Session>().room.as_ref().is_some_and(|r| r.code == "GGGGG" && r.locked)
        }),
        Click(Id::OpenFriends, 0.5),
        Release,
        Check("who is in the lobby can become a friend", |w| {
            friends(w).entries(w.resource::<Session>()).iter().any(|e| e.code == fake::code(0))
        }),
        Shot("friends-lobby"),
        Click(Id::Pal(fake::MIKA.0), 0.5),
        Release,
        Shot("friend-invite"),
        Click(Id::Invite, 0.2),
        Release,
        Check("a friend can be invited", |w| friends(w).is_invited(fake::MIKA)),
        Shot("friend-invited"),
        ESC,
        ESC,
        Check("back in the lobby", |w| page(w) == Some(Page::Room) && focus(w) == Some(Id::OpenFriends)),
        Click(Id::Person(0), 0.5),
        Release,
        Check("choosing a player leads to more about them", |w| page(w) == Some(Page::Person) && focus(w) == Some(Id::Mute)),
        Shot("person"),
        Click(Id::Report, 0.2),
        Release,
        Check("a report asks what for, and one press too many sends nothing", |w| page(w) == Some(Page::Report) && focus(w) == Some(Id::Back)),
        Shot("person-report"),
        Click(Id::ReportFor(protocol::Why::Insults), 0.2),
        Release,
        Check("it goes to the server", |w| page(w) == Some(Page::Person) && w.resource::<Session>().reported == [0]),
        Shot("person-reported"),
        Click(Id::Block, 0.2),
        Release,
        ENTER,
        Wait(0.2),
        Check("nothing is heard or read of who is blocked", |w| {
            let quiet = w.resource::<Session>().chat.iter().all(|l| l.from != 0);
            quiet && w.resource::<Voice>().gain(0) == 0.0
        }),
        ESC,
        Shot("room-blocked"),
        Click(Id::Person(0), 0.5),
        Release,
        ENTER,
        Check("until that is undone", |w| w.resource::<Voice>().gain(0) == 1.0),
        ESC,
        Click(Id::OpenFriends, 0.5),
        Release,
        Click(Id::Pal(fake::MIKA.0), 0.5),
        Release,
        Click(Id::Follow, 0.2),
        Release,
        Check("leaving a lobby for a friend asks first", |w| {
            w.resource::<Session>().room.as_ref().is_some_and(|r| r.code == "GGGGG")
        }),
        Shot("friend-follow"),
        ENTER,
        Wait(1.4),
        Check("and then goes there", |w| {
            page(w) == Some(Page::Room) && w.resource::<Session>().room.as_ref().is_some_and(|r| r.code == "FFFFF")
        }),
        ESC,
        ESC,
        ESC,
        Check("back where the friends are", |w| page(w) == Some(Page::Main) && focus(w) == Some(Id::OpenFriends)),
        DOWN,
        // Driver.
        DOWN,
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
        RIGHT,
        Wait(1.0),
        Shot("driver-woolly"),
        Check("the last one is Gus Woolly", |w| settings(w).driver == cast::look(6)),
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
        Check("down leaves the colors", |w| focus(w) == Some(Id::Part(Slot::Shape))),
        Click(Id::Tint(Slot::Top, 1), 0.5),
        Release,
        Click(Id::Chip(7), 0.5),
        Release,
        ESC,
        Check("clicking a color shows all of them", |w| settings(w).driver.pick(Slot::Top).colors[1] == 7 && focus(w) == Some(Id::Tint(Slot::Top, 1))),
        UP,
        UP,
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
        Click(Id::OpenEmotes, 0.2),
        Release,
        Check("the wheel of emotes has a page of its own", |w| page(w) == Some(Page::Emotes) && focus(w) == Some(Id::Emote(0))),
        DOWN,
        Wait(1.0),
        Shot("emotes"),
        LEFT,
        LEFT,
        Check("a place gets whatever else the player has", |w| {
            settings(w).emotes[1] == *crate::emotes::Choice::all(settings(w)).last().unwrap()
        }),
        Wait(1.6),
        Shot("emotes-dance"),
        RIGHT,
        RIGHT,
        Check("and goes round", |w| settings(w).emotes == crate::emotes::USUAL),
        ESC,
        Check("back at the driver", |w| page(w) == Some(Page::Driver)),
        Click(Id::Preset, 0.2),
        Release,
        ESC,
        Check("back from the driver", |w| focus(w) == Some(Id::OpenDriver)),
        // Shop.
        DOWN,
        ENTER,
        Check("the shop opens on its first tab", |w| {
            page(w) == Some(Page::Shop) && focus(w) == Some(Id::Aisle(Aisle::Car)) && w.resource::<Menu>().filter == Filter::All
        }),
        DOWN,
        ENTER,
        ENTER,
        Check("nothing is free", |w| {
            focus(w) == Some(goods("midnight")) && settings(w).bought.is_empty() && settings(w).outfit().wear == default()
        }),
        Check("but it can be tried on", |w| tries(w, "midnight")),
        Wait(1.0),
        Shot("shop-poor"),
        Do(|w| w.resource_mut::<Settings>().style_points = 6_000),
        DOWN,
        ENTER,
        Check("it asks before it takes any points", |w| {
            settings(w).bought.is_empty() && settings(w).style_points == 6_000
        }),
        Shot("shop-asking"),
        DOWN,
        UP,
        ENTER,
        Check("and again after looking at something else", |w| settings(w).bought.is_empty()),
        ENTER,
        Check("the second Enter buys it and puts it on", |w| {
            has_on(w, "mint") && settings(w).bought == ["mint"] && settings(w).style_points == 5_000
        }),
        Wait(1.0),
        Shot("shop-paint"),
        ENTER,
        Check("Enter takes it off", |w| !has_on(w, "mint") && settings(w).bought == ["mint"]),
        ENTER,
        Check("and on again, for nothing", |w| has_on(w, "mint") && settings(w).style_points == 5_000),
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Car)),
        RIGHT,
        Check("the next car has nothing on yet", |w| !has_on(w, "mint")),
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            let mut outfit = s.outfit();
            ["lilac", "flames", "golden"].into_iter().filter_map(shop::find).for_each(|i| outfit.put_on(i));
            s.set_outfit(outfit);
        }),
        Wait(1.0),
        Shot("shop-other-car"),
        LEFT,
        Check("and the first still has its own on", |w| has_on(w, "mint") && !has_on(w, "flames")),
        Wait(1.0),
        Shot("shop-first-car"),
        Do(|w| w.resource_mut::<Menu>().focus = Some(goods("mint"))),
        UP,
        UP,
        Check("up leads to the open tab", |w| focus(w) == Some(Id::Aisle(Aisle::Car))),
        Check("only what is on shows from there", |w| tries(w, "mint")),
        RIGHT,
        Check("right opens the next one", |w| w.resource::<Menu>().aisle == Aisle::Extras && focus(w) == Some(Id::Aisle(Aisle::Extras))),
        LEFT,
        DOWN,
        Pad(pad::RIGHT),
        Pad(pad::RIGHT),
        Check("from a thing, right leads to the next group", |w| focus(w) == Some(goods("swoosh"))),
        Wait(0.5),
        Shot("shop-stripes"),
        Pad(pad::DOWN),
        Pad(pad::A),
        Pad(pad::A),
        Check("what has to be earned can't be bought", |w| {
            focus(w) == Some(goods("number")) && tries(w, "number") && settings(w).bought == ["mint"] && settings(w).style_points == 5_000
        }),
        Wait(0.5),
        Shot("shop-locked-once"),
        Pad(pad::UP),
        Pad(pad::A),
        Pad(pad::A),
        Check("a gamepad can buy", |w| has_on(w, "swoosh")),
        // The buttons of a wheel: plus, then cross.
        Do(|w| w.resource_mut::<Settings>().style_points = 3_000),
        Pad(19),
        Pad(0),
        Pad(0),
        Check("a wheel can buy", |w| has_on(w, "whitewall") && settings(w).style_points == 1_500),
        Wait(1.0),
        Shot("shop-wheels"),
        Pad(4),
        Check("a paddle turns to the next tab, to look on there", |w| {
            w.resource::<Menu>().aisle == Aisle::Extras && focus(w) == Some(goods("horn_duck"))
        }),
        Pad(pad::LB),
        Check("and a shoulder button back", |w| focus(w) == Some(goods("midnight"))),
        Key(KeyCode::KeyE),
        Key(KeyCode::KeyQ),
        Check("and so do keys", |w| focus(w) == Some(goods("midnight"))),
        Do(|w| scroll_to(w, "glow_disco")),
        Click(goods("glow_disco"), 0.5),
        Release,
        Check("what costs too much stays there", |w| {
            tries(w, "glow_disco") && !has_on(w, "glow_disco") && settings(w).bought.len() == 3
        }),
        Wait(1.0),
        Shot("shop-glow"),
        Do(|w| scroll_to(w, "plate_europe")),
        Click(goods("plate_europe"), 0.5),
        Release,
        Click(goods("plate_europe"), 0.5),
        Release,
        Check("two clicks buy as well", |w| has_on(w, "plate_europe") && settings(w).style_points == 500),
        Wait(1.0),
        Shot("shop-plate"),
        // Which things there are.
        Click(Id::Filter(Filter::Mine), 0.5),
        Release,
        Check("only what is mine", |w| {
            let menu = w.resource::<Menu>();
            let things: Vec<Id> = menu.stock.iter().filter_map(|l| l.id()).collect();
            things == ["mint", "swoosh", "whitewall", "plate_europe"].map(goods)
        }),
        Wait(0.3),
        Shot("shop-mine"),
        RIGHT,
        Check("nothing costs so little", |w| w.resource::<Menu>().filter == Filter::Afford && w.resource::<Menu>().stock.is_empty()),
        Wait(0.3),
        Shot("shop-afford-nothing"),
        LEFT,
        LEFT,
        LEFT,
        Check("left of the filter are the tabs", |w| focus(w) == Some(Id::Aisle(Aisle::Car)) && w.resource::<Menu>().filter == Filter::All),
        // As long as they get.
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            s.style_points = 1_234_567;
            s.counts = crate::feats::Counts::from_text("cuts=37 courses=1023 thrown_out=9");
        }),
        Click(Id::Aisle(Aisle::Ball), 0.5),
        Release,
        Click(goods("ball_smile"), 0.5),
        Release,
        Wait(1.0),
        Shot("shop-ball"),
        Do(|w| scroll_to(w, "trail_ducks")),
        Click(goods("trail_ducks"), 0.5),
        Release,
        Wait(1.0),
        Shot("shop-trail"),
        Click(Id::Aisle(Aisle::Driver), 0.5),
        Release,
        Do(|w| scroll_to(w, "hat_green")),
        Click(goods("hat_green"), 0.5),
        Release,
        ENTER,
        Check("clothes go on the driver", |w| has_on(w, "hat_green")),
        Wait(1.0),
        Shot("shop-clothes"),
        Do(|w| scroll_to(w, "eyes_hypno")),
        Click(goods("eyes_hypno"), 0.5),
        Release,
        Check("glasses go on the driver as well", |w| tries(w, "eyes_hypno")),
        Wait(1.0),
        Shot("shop-glasses"),
        Do(|w| scroll_to(w, "move_swing")),
        Click(goods("move_swing"), 0.5),
        Release,
        Check("a celebration is shown", |w| w.resource::<Menu>().celebrating()),
        Wait(1.4),
        Shot("shop-moves"),
        Click(Id::Aisle(Aisle::Driver), 0.5),
        Release,
        Pad(pad::LB),
        Check("from a tab, a shoulder button leads to the one before", |w| focus(w) == Some(Id::Aisle(Aisle::Extras))),
        DOWN,
        Check("a horn sounds as soon as it is looked at", |w| w.resource::<Menu>().tried_horn() == 1),
        Wait(1.0),
        Check("but not for long", |w| w.resource::<Menu>().tried_horn() == 0),
        Shot("shop-horn"),
        // Past the speakers.
        RIGHT,
        RIGHT,
        Check("the dashboard has something to look at", |w| tries(w, "bobble_dog")),
        Wait(1.0),
        Shot("shop-bobble"),
        Do(|w| scroll_to(w, "bobble_flag")),
        Click(goods("bobble_flag"), 0.5),
        Release,
        Wait(1.0),
        Shot("shop-cut-counter"),
        Do(|w| scroll_to(w, "bobble_dog")),
        Click(goods("bobble_dog"), 0.5),
        Release,
        RIGHT,
        // On a roof, as on the front page. On a scooter they sit behind the driver.
        Do(|w| w.resource_mut::<Settings>().car = CarKind::Coupe),
        Wait(1.0),
        Shot("shop-buddy"),
        Do(|w| w.resource_mut::<Settings>().car = CarKind::Scooter),
        LEFT,
        LEFT,
        LEFT,
        LEFT,
        Check("left of the first group is the tab before", |w| w.resource::<Menu>().aisle == Aisle::Car),
        // The turntable shows everything that is on.
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            let mut outfit = s.outfit();
            for item in ["buddy_rex", "bobble_flag"].into_iter().filter_map(shop::find) {
                s.bought.push(item.key.into());
                outfit.put_on(item);
            }
            s.set_outfit(outfit);
        }),
        Do(|w| scroll_to(w, "shark")),
        Click(goods("shark"), 0.5),
        Release,
        Wait(1.0),
        Check("how far it is", |w| {
            let shark = shop::find("shark").and_then(crate::feats::behind);
            shark.is_some_and(|f| f.done(settings(w)) == 37 && f.goal == 100)
        }),
        Shot("shop-locked"),
        // Earned while looking elsewhere.
        ESC,
        Do(|w| {
            w.resource_mut::<Settings>().counts = crate::feats::Counts::from_text("cuts=99");
            let new = crate::feats::note(&mut w.resource_mut::<Settings>(), crate::feats::Deed::Cut);
            w.resource_mut::<crate::feats::News>().0.extend(new);
        }),
        Wait(1.0),
        Check("it is theirs, and new", |w| settings(w).bought.iter().any(|b| b == "shark") && settings(w).fresh == ["shark"]),
        Shot("unlocked-menu"),
        ENTER,
        Wait(0.3),
        Shot("shop-new"),
        Do(|w| scroll_to(w, "shark")),
        Wait(0.2),
        Shot("shop-new-item"),
        Click(goods("shark"), 0.5),
        Release,
        Check("one look and it is new no more, and it costs nothing", |w| {
            settings(w).fresh.is_empty() && has_on(w, "shark") && settings(w).style_points == 1_234_567 - 4_000
        }),
        // What moves by itself.
        Do(|w| scroll_to(w, "paint_lava")),
        Click(goods("paint_lava"), 0.5),
        Release,
        Check("paint_lava is shown", |w| tries(w, "paint_lava")),
        Wait(1.0),
        Shot("shop-living"),
        Do(|w| w.resource_mut::<Settings>().unlocked.extend(sim::Road::LEGENDARY.map(|r| r.legend()).into_iter().take(2))),
        Do(|w| scroll_to(w, "paint_midas")),
        Click(goods("paint_midas"), 0.5),
        Release,
        Wait(0.5),
        Check("two legends of five towards the Midas car", |w| {
            let gold = shop::find("paint_midas").and_then(crate::feats::behind);
            gold.is_some_and(|f| f.done(settings(w)) == 2 && f.goal == 5) && !has_on(w, "paint_midas")
        }),
        Shot("shop-midas"),
        Do(|w| {
            let garage = &mut w.resource_mut::<Settings>().unlocked;
            garage.truncate(garage.len() - 2);
        }),
        Click(Id::Aisle(Aisle::Extras), 0.5),
        Release,
        Do(|w| scroll_to(w, "smoke_dragon")),
        Click(goods("smoke_dragon"), 0.5),
        Release,
        Check("smoke_dragon is shown", |w| tries(w, "smoke_dragon")),
        Wait(3.4),
        Shot("shop-smoke"),
        Do(|w| scroll_to(w, "enter_heli")),
        Click(goods("enter_heli"), 0.5),
        Release,
        Check("enter_heli is shown", |w| tries(w, "enter_heli")),
        Wait(2.0),
        Shot("shop-entrance"),
        Click(Id::TryOut, 0.2),
        Release,
        Wait(1.8),
        Check("an entrance is tried from the introduction on", |w| {
            page(w).is_none() && settings(w).trial == Some("enter_heli") && game(w).intro().is_some()
        }),
        Shot("trying-entrance"),
        ENTER,
        Check("which can still be skipped", |w| game(w).intro().is_none()),
        ESC,
        Click(Id::QuitToMenu, 0.2),
        Release,
        Click(Id::Aisle(Aisle::Ball), 0.5),
        Release,
        Do(|w| scroll_to(w, "ball_comet")),
        Click(goods("ball_comet"), 0.5),
        Release,
        Check("ball_comet is shown", |w| tries(w, "ball_comet")),
        Wait(1.0),
        Shot("shop-comet"),
        Do(|w| scroll_to(w, "ball_disco")),
        Click(goods("ball_disco"), 0.5),
        Release,
        Check("ball_disco is shown", |w| tries(w, "ball_disco")),
        Wait(1.0),
        Shot("shop-disco"),
        Do(|w| scroll_to(w, "blast_kraken")),
        Wait(1.6),
        Shot("shop-blast"),
        // Trying things on.
        Click(goods("blast_kraken"), 0.5),
        Release,
        // Cut Up has no ball to show it with, so it is shown on another road.
        Do(|w| w.resource_mut::<Settings>().solo.road = sim::Road::CutUp),
        Click(Id::TryOut, 0.2),
        Release,
        Do(|w| w.resource_mut::<Settings>().solo.road = sim::Road::default()),
        Check("a show can be seen for nothing", |w| {
            page(w).is_none() && settings(w).trial == Some("blast_kraken") && !has_on(w, "blast_kraken")
        }),
        Wait(1.5),
        Shot("trying"),
        Wait(6.0),
        Check("the ball drops by itself", |w| game(w).world.phase == Phase::Done && game(w).finale.is_some()),
        Shot("trying-show"),
        Wait(6.0),
        Shot("trying-end"),
        Do(press_a),
        Wait(0.3),
        Do(let_go),
        Wait(0.2),
        Check("and it goes back to where it was", |w| {
            page(w) == Some(Page::Shop) && focus(w) == Some(goods("blast_kraken")) && settings(w).trial.is_none()
        }),
        Check("nothing was earned or bought", |w| settings(w).style_points == 1_230_567 && !has_on(w, "blast_kraken")),
        Click(Id::Aisle(Aisle::Extras), 0.5),
        Release,
        DOWN,
        Pad(pad::X),
        Wait(0.3),
        Check("a gamepad can try a horn out in a round", |w| {
            page(w).is_none() && settings(w).trial == Some("horn_duck") && game(w).world.phase != Phase::Done
        }),
        Do(|w| w.resource_mut::<crate::feats::News>().0.extend(shop::find("move_swing"))),
        Wait(0.3),
        Check("what is unlocked waits for the end of the round", |w| w.resource::<crate::feats::News>().0.len() == 1),
        ESC,
        Click(Id::QuitToMenu, 0.2),
        Release,
        Check("leaving it leads back to the shop too", |w| {
            page(w) == Some(Page::Shop) && focus(w) == Some(goods("horn_duck")) && settings(w).trial.is_none()
        }),
        Click(Id::Aisle(Aisle::Ball), 0.5),
        Release,
        DOWN,
        RIGHT,
        RIGHT,
        RIGHT,
        Check("after the balls come the bikes", |w| focus(w) == Some(Id::Bike(CarKind::Cruiser))),
        Do(|w| w.resource_mut::<Settings>().unlocked.retain(|c| !shop::BIKES.contains(c))),
        ENTER,
        Check("a bike in the shop asks first too", |w| !settings(w).owns(CarKind::Cruiser)),
        DOWN,
        Wait(1.0),
        Shot("shop-bikes"),
        Click(Id::TryOut, 0.2),
        Release,
        // Until the badge has slid in.
        Wait(2.5),
        Check("a bike can be ridden for nothing", |w| {
            page(w).is_none() && game(w).world.car.kind == CarKind::DirtBike && !settings(w).owns(CarKind::DirtBike)
        }),
        Shot("trying-bike"),
        ESC,
        Click(Id::Restart, 0.2),
        Release,
        Check("also from the start again", |w| game(w).world.car.kind == CarKind::DirtBike),
        ESC,
        Click(Id::QuitToMenu, 0.2),
        Release,
        Check("and back to the shop from there", |w| {
            page(w) == Some(Page::Shop) && focus(w) == Some(Id::Bike(CarKind::DirtBike)) && settings(w).trial.is_none()
        }),
        RIGHT,
        Check("after the last group comes the first", |w| focus(w) == Some(goods("midnight"))),
        ESC,
        Check("back from the shop", |w| page(w) == Some(Page::Main) && focus(w) == Some(Id::Shop)),
        // The driver page has what was bought, and nothing that was not.
        UP,
        ENTER,
        Click(Id::Part(Slot::Hat), 0.2),
        LEFT,
        RIGHT,
        Check("a bought hat is among the others", |w| has_on(w, "hat_green")),
        RIGHT,
        Check("the others are not", |w| settings(w).driver.part(Slot::Hat).key == "beanie"),
        RIGHT,
        Check("and then there is none", |w| settings(w).driver.pick(Slot::Hat).part == 0),
        Release,
        ESC,
        Do(|w| {
            let usual = Settings::default();
            let mut s = w.resource_mut::<Settings>();
            (s.style_points, s.looks, s.driver) = (0, usual.looks, usual.driver);
            s.bought.clear();
            (s.counts, s.fresh) = default();
        }),
        DOWN,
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
        // As long as they get.
        Do(|w| {
            let named = |name: &str| (name.to_owned(), name.to_owned());
            let mut voice = w.resource_mut::<Voice>();
            voice.speakers = vec![named("Mixing Desk Aux Input (Acme-Audio Mixing Desk AUX Virtual)")];
            voice.microphones = vec![named("Acme Built-in Audio Analog Stereo Monitor Input Number 2")];
        }),
        Click(Id::Speakers, 0.96),
        Release,
        Check("another device plays the sound", |w| settings(w).speakers.starts_with("Mixing Desk")),
        Shot("settings-speakers"),
        Click(Id::Speakers, 0.96),
        Release,
        Check("and back to the usual one", |w| settings(w).speakers.is_empty()),
        Click(Id::Tab(Tab::Voice), 0.5),
        Release,
        Check("voice is off until it is wanted, and the microphone closed", |w| {
            !settings(w).voice && !w.resource::<Voice>().has_mic()
        }),
        Shot("settings-voice-off"),
        DOWN,
        ENTER,
        Wait(0.6),
        Check("the meter shows the microphone", |w| {
            let voice = w.resource::<Voice>();
            // It has a thread and a clock of its own, while ours stands still.
            let _ = (0..200).any(|_| voice.level() > 0.3 || { std::thread::sleep(Duration::from_millis(10)); false });
            settings(w).voice && voice.has_mic() && voice.level() > 0.3
        }),
        Shot("settings-voice"),
        Click(Id::VoiceEffects, 0.96),
        Release,
        Click(Id::VoiceEffects, 0.96),
        Release,
        Check("the effects of voices can be off", |w| settings(w).voice_effects == crate::audio::VoiceEffects::Off),
        Shot("settings-voice-clean"),
        RIGHT,
        Check("and on again", |w| settings(w).voice_effects == crate::audio::VoiceEffects::Headphones),
        Click(Id::Microphone, 0.96),
        Release,
        Shot("settings-microphone"),
        Do(|w| {
            w.resource_mut::<Settings>().microphone.clear();
            w.resource_mut::<Voice>().microphones.clear();
        }),
        Click(Id::OpenMic, 0.9),
        Release,
        Click(Id::Knob(Knob::Gate), 0.5),
        Release,
        Check("an open microphone has a gate", |w| {
            settings(w).open_mic && (settings(w).noise_gate - 0.5).abs() < 0.03
        }),
        Shot("settings-voice-open"),
        Click(Id::Microphone, 0.9),
        Release,
        Check("one can just listen", |w| {
            settings(w).microphone == crate::voice::NO_MIC && !w.resource::<Voice>().has_mic()
        }),
        Click(Id::Microphone, 0.9),
        Release,
        Click(Id::Tab(Tab::Video), 0.5),
        Release,
        DOWN,
        DOWN,
        DOWN,
        DOWN,
        DOWN,
        ENTER,
        Check("motion is reduced", |w| settings(w).effects == crate::Effects::Reduced),
        Do(|w| w.resource_mut::<Settings>().fps = true),
        Wait(0.7),
        Shot("settings-video"),
        Do(|w| w.resource_mut::<Settings>().fps = false),
        ENTER,
        ENTER,
        UP,
        UP,
        UP,
        UP,
        UP,
        RIGHT,
        Check("right opens the next tab", |w| w.resource::<Menu>().tab == Tab::Controls),
        DOWN,
        Shot("settings-controls"),
        Do(|w| w.resource_mut::<Controls>().wheel.device = Some("Logitech G29".into())),
        Wait(0.3),
        Shot("settings-controls-wheel"),
        // With a gamepad there is one more thing to choose, and all of it still fits.
        Do(|w| gamepad(w, true)),
        Wait(0.3),
        Shot("settings-controls-both"),
        Click(Id::RiderStick, 0.9),
        Release,
        Check("the stick is for the view", |w| !settings(w).rider_stick),
        Do(|w| w.resource_mut::<Settings>().rider_stick = true),
        Do(|w| gamepad(w, false)),
        Do(|w| w.resource_mut::<Controls>().wheel.device = None),
        Click(Id::Tab(Tab::Buttons), 0.5),
        Release,
        Do(|w| w.resource_mut::<Menu>().device = Device::Keyboard),
        Wait(0.3),
        Shot("settings-buttons"),
        Click(Id::Bind(Action::Horn, 0), 0.5),
        Release,
        Check("the horn waits for a key", |w| w.resource::<Menu>().asks()),
        Shot("buttons-ask"),
        Key(KeyQ),
        Check("a key in use changes places", |w| {
            !w.resource::<Menu>().asks()
                && bound(w, Device::Keyboard, Action::Horn) == key(KeyQ)
                && bound(w, Device::Keyboard, Action::GearDown) == key(KeyF)
                && page(w) == Some(Page::Settings)
        }),
        Shot("buttons-swapped"),
        ENTER,
        ENTER,
        Check("the key that chooses in the menus can't be taken", |w| {
            w.resource::<Menu>().asks() && bound(w, Device::Keyboard, Action::Horn) == key(KeyQ)
        }),
        ESC,
        Check("Escape leaves it as it is, and the page open", |w| {
            !w.resource::<Menu>().asks() && page(w) == Some(Page::Settings)
                && bound(w, Device::Keyboard, Action::Horn) == key(KeyQ)
        }),
        ENTER,
        Key(ArrowUp),
        Check("an arrow key can drive and still finds the way in the menus", |w| {
            bound(w, Device::Keyboard, Action::Horn) == key(ArrowUp)
        }),
        UP,
        Check("which it does", |w| focus(w).is_some_and(|f| f != Id::Bind(Action::Horn, 0))),
        Click(Id::ResetBind(Action::Horn), 0.5),
        Release,
        Check("one can go back to what it was", |w| bound(w, Device::Keyboard, Action::Horn) == key(KeyF)),
        Click(Id::Bind(Action::Horn, 0), 0.5),
        Release,
        Wait(16.0),
        Check("nobody has to press anything", |w| {
            !w.resource::<Menu>().asks() && bound(w, Device::Keyboard, Action::Horn) == key(KeyF)
        }),
        Click(Id::ResetBinds, 0.5),
        Release,
        Check("all of them asks first", |w| settings(w).binds != Default::default()),
        ENTER,
        Check("the second time does it", |w| settings(w).binds == Default::default()),
        // A gamepad, all by itself.
        Click(Id::BindDevice, 0.95),
        Release,
        Check("each device has its own", |w| w.resource::<Menu>().device == Device::Gamepad),
        Shot("buttons-gamepad"),
        Pad(pad::DOWN),
        Pad(pad::DOWN),
        Pad(pad::DOWN),
        Pad(pad::DOWN),
        Pad(pad::DOWN),
        Check("its own arrow pad goes down the list", |w| focus(w) == Some(Id::Bind(Action::Handbrake, 0))),
        Pad(pad::A),
        Pad(pad::DOWN),
        Check("a button of the arrow pad can be taken", |w| {
            bound(w, Device::Gamepad, Action::Handbrake) == [Some(Press::Button(pad::DOWN)), None]
                && focus(w) == Some(Id::Bind(Action::Handbrake, 0))
        }),
        Pad(pad::DOWN),
        Check("and goes on finding the way", |w| focus(w) == Some(Id::Bind(Action::Boost, 0))),
        Pad(pad::A),
        Pad(pad::A),
        Check("and so does the one that chooses", |w| {
            bound(w, Device::Gamepad, Action::Boost) == [Some(Press::Button(pad::A)), None]
        }),
        Pad(pad::A),
        Pad(pad::MENU),
        Check("the menu button can't be taken", |w| {
            !w.resource::<Menu>().asks() && bound(w, Device::Gamepad, Action::Boost) == [Some(Press::Button(pad::A)), None]
        }),
        Shot("buttons-gamepad-changed"),
        // A wheel, whose axes rest where they like.
        Click(Id::BindDevice, 0.95),
        Release,
        Do(|w| w.resource_mut::<Controls>().wheel.axes = vec![0.1, 1.0, 1.0, 1.0]),
        Click(Id::Bind(Action::Gas, 0), 0.5),
        Release,
        Do(|w| w.resource_mut::<Controls>().wheel.axes = vec![-0.8, 0.6, 0.8, 1.0]),
        Check("a nudge of the wheel or a pedal is not enough", |w| w.resource::<Menu>().asks()),
        Shot("buttons-wheel"),
        Do(|w| w.resource_mut::<Controls>().wheel.axes = vec![-0.8, 0.6, -0.9, 1.0]),
        Wait(0.3),
        Check("pedals can be swapped", |w| {
            bound(w, Device::Wheel, Action::Gas)[0] == Some(Press::Axis(2, false))
                && bound(w, Device::Wheel, Action::Brake)[0] == Some(Press::Axis(1, false))
        }),
        Do(|w| w.resource_mut::<Controls>().wheel.axes = vec![0.0, 1.0, 1.0, 1.0]),
        Click(Id::Bind(Action::Right, 0), 0.5),
        Release,
        Do(|w| w.resource_mut::<Controls>().wheel.axes = vec![-0.5, 1.0, 1.0, 1.0]),
        Wait(0.3),
        Check("and steering turned round", |w| {
            bound(w, Device::Wheel, Action::Right)[0] == Some(Press::Axis(0, false))
        }),
        Shot("buttons-wheel-changed"),
        Do(|w| {
            w.resource_mut::<Controls>().wheel.axes.clear();
            w.resource_mut::<Settings>().binds = Default::default();
        }),
        Click(Id::Tab(Tab::Controls), 0.5),
        Release,
        Do(|w| w.resource_mut::<Controls>().wheel.device = Some("Logitech G29".into())),
        Wait(0.3),
        Click(Id::Knob(Knob::WheelStrength), 1.0),
        Release,
        Check("wheel strength stops at the limit", |w| {
            settings(w).wheel_strength == wheel::limiter::MAX_FORCE
        }),
        Do(|w| w.resource_mut::<Controls>().wheel.device = None),
        Wait(0.3),
        Click(Id::Knob(Knob::Vibration), 0.0),
        Release,
        Check("vibration can be turned off", |w| settings(w).vibration == 0.0),
        Key(BracketLeft),
        Check("driving shortcuts are off in menus", |w| {
            settings(w).wheel_strength == wheel::limiter::MAX_FORCE
        }),
        Click(Id::Tab(Tab::Player), 0.5),
        Release,
        DOWN,
        Type("ernbe"),
        Check("typing goes into the field", |w| {
            settings(w).player_name == "Playerernbe" && settings(w).effects == crate::Effects::Full
        }),
        LEFT,
        LEFT,
        LEFT,
        Type("r"),
        Check("the arrows move the caret in it", |w| settings(w).player_name == "Playererrnbe" && focus(w) == Some(Id::Name)),
        Shot("settings-caret"),
        Key(Delete),
        RIGHT,
        Key(Backspace),
        Check("and both ways to erase work there", |w| settings(w).player_name == "Playererre"),
        Key(Home),
        Type("b"),
        Key(End),
        Type("b"),
        Check("to its beginning and its end", |w| settings(w).player_name == "bPlayererreb"),
        Do(|w| click_letter(w, Id::Name, 3)),
        Release,
        Type("n"),
        Check("a click puts it between two letters", |w| settings(w).player_name == "bPlnayererreb"),
        Do(|w| {
            w.resource_mut::<Settings>().player_name = "Playerernbe".into();
            w.resource_mut::<Settings>().server = "wss://the-long-way-round-to-the-club.golf.example.com/play".into();
            w.resource_mut::<Menu>().focus = Some(Id::Server);
        }),
        Shot("settings-long-end"),
        Key(Home),
        RIGHT,
        RIGHT,
        RIGHT,
        Shot("settings-long-start"),
        Do(|w| {
            w.resource_mut::<Settings>().server = "golf.example.com".into();
            w.resource_mut::<Menu>().focus = Some(Id::Name);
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
        UP,
        UP,
        UP,
        Do(|w| {
            w.resource_mut::<Settings>().server.clear();
            w.resource_mut::<Session>().left = None;
        }),
        ENTER,
        Check("the first time the game says where it would go, and goes nowhere yet", |w| {
            page(w) == Some(Page::Welcome) && focus(w) == Some(Id::Home) && settings(w).server.is_empty()
        }),
        Shot("host-first"),
        ENTER,
        Check("one press is enough for Zoomer's own server", |w| page(w) == Some(Page::Door) && settings(w).server == crate::net::HOME),
        Do(|w| w.resource_mut::<Settings>().server.clear()),
        ESC,
        ENTER,
        DOWN,
        ENTER,
        Check("another one can be typed", |w| {
            page(w) == Some(Page::Host) && focus(w) == Some(Id::Host) && settings(w).server.is_empty()
        }),
        Shot("host-empty"),
        ENTER,
        Check("and stays there until it has one", |w| page(w) == Some(Page::Host)),
        ESC,
        Check("or goes back", |w| page(w) == Some(Page::Welcome) && focus(w) == Some(Id::Elsewhere)),
        ESC,
        Check("all the way", |w| page(w) == Some(Page::Main) && focus(w) == Some(Id::Multiplayer)),
        ENTER,
        DOWN,
        ENTER,
        Type("golf:x"),
        ENTER,
        Check("a slip is no address", |w| settings(w).server.is_empty() && page(w) == Some(Page::Host)),
        Shot("host-wrong"),
        Key(Backspace),
        Key(Backspace),
        Type(".example.com"),
        Shot("host"),
        // The invite of a friend has the lobby too.
        Do(|w| w.resource_mut::<Menu>().pocket = " ws://golf.example.com#ACDE3\n".into()),
        Click(Id::PasteInvite, 0.5),
        Release,
        Check("an invite has the server and the lobby", |w| w.resource::<Menu>().host == "ws://golf.example.com#ACDE3" && focus(w) == Some(Id::Visit)),
        Shot("host-invite"),
        Do(|w| w.resource_mut::<Menu>().host = "golf.example.com".into()),
        Click(Id::Host, 0.1),
        Release,
        ENTER,
        Check("the address is kept", |w| settings(w).server == "golf.example.com"),
        Wait(0.3),
        Check("lobby starts outside a room", |w| page(w) == Some(Page::Door) && focus(w) == Some(Id::NewLobby)),
        Shot("door"),
        LEFT,
        Check("left leads to the list", |w| matches!(focus(w), Some(Id::Lobby(_)))),
        Click(Id::Lobby(*b"JJJJJ"), 0.5),
        DOWN,
        DOWN,
        Check("the list goes on past what is in view", |w| {
            focus(w) == Some(Id::Lobby(*b"LLLLL")) && w.resource::<Menu>().scroll == 2
        }),
        Release,
        Shot("door-list"),
        Do(|w| {
            // Somebody opened a lobby, so all others moved down.
            let mut session = w.resource_mut::<Session>();
            let first = session.listing.lobbies.remove(0);
            session.listing.lobbies.push(first);
        }),
        Wait(0.2),
        Check("the focus stays with its lobby when the list changes", |w| {
            focus(w) == Some(Id::Lobby(*b"LLLLL")) && page(w) == Some(Page::Door)
        }),
        DOWN,
        DOWN,
        Check("after the last lobby comes the rest of the page", |w| focus(w) == Some(Id::Name)),
        Do(|w| {
            let mut session = w.resource_mut::<Session>();
            session.listing.lobbies.clear();
        }),
        Shot("door-empty"),
        Do(|w| {
            w.resource_mut::<Session>().listing = crate::net::Listing {
                find: crate::net::Find::Offline(
                    "Can't reach the server. Check its address and your internet connection.".into(),
                ),
                ..default()
            };
        }),
        Shot("door-offline"),
        Click(Id::Elsewhere, 0.5),
        Release,
        Check("another server can be chosen when one is gone", |w| page(w) == Some(Page::Host) && w.resource::<Menu>().host == "golf.example.com"),
        ESC,
        Check("or the same one kept", |w| page(w) == Some(Page::Door) && settings(w).server == "golf.example.com"),
        Do(|w| {
            let find = crate::net::Find::Offline(protocol::Error::Version(protocol::VERSION - 1).text().into());
            w.resource_mut::<Session>().listing = crate::net::Listing { find, ..default() };
        }),
        Shot("door-older-server"),
        Do(|w| {
            let find = crate::net::Find::Offline(protocol::Error::Version(protocol::VERSION + 1).text().into());
            w.resource_mut::<Session>().listing = crate::net::Listing { find, ..default() };
            update(w, offer(None));
        }),
        Shot("door-newer-server"),
        DOWN,
        LEFT,
        Check("left leads to the update", |w| focus(w) == Some(Id::OpenUpdate)),
        ENTER,
        Check("a newer server leads to the update", |w| page(w) == Some(Page::Update) && focus(w) == Some(Id::TakeUpdate)),
        ESC,
        Check("and back to the lobbies", |w| page(w) == Some(Page::Door)),
        Do(|w| update(w, Update::Nothing)),
        // A server that wants a password, first by gamepad and then by keyboard.
        Do(|w| {
            let mut session = w.resource_mut::<Session>();
            let house = protocol::House {
                name: "W".repeat(protocol::LOBBY_NAME_LENGTH),
                ..default()
            };
            session.listing = crate::net::Listing {
                find: crate::net::Find::Online,
                gate: protocol::Gate::Locked,
                house,
                ping_ms: Some(38.0),
                ..default()
            };
        }),
        Click(Id::Password, 0.5),
        Release,
        Shot("door-locked"),
        Pad(pad::A),
        Check("the password of a server can be typed with a gamepad", |w| page(w) == Some(Page::Board)),
        Pad(pad::A),
        Click(Id::Done, 0.5),
        Release,
        Check("and then sent", |w| page(w) == Some(Page::Door) && focus(w) == Some(Id::Unlock)),
        Pad(pad::A),
        Wait(0.2),
        Check("a wrong password keeps the server closed", |w| {
            let session = w.resource::<Session>();
            session.listing.gate == protocol::Gate::Wrong
                && page(w) == Some(Page::Door)
                && focus(w) == Some(Id::Password)
                && w.resource::<Menu>().password.is_empty()
        }),
        Shot("door-wrong"),
        Type("beer"),
        ENTER,
        Wait(0.2),
        Check("the right one shows the lobbies", |w| {
            let listing = &w.resource::<Session>().listing;
            listing.gate == protocol::Gate::Open && !listing.lobbies.is_empty() && page(w) == Some(Page::Door)
        }),
        Do(|w| {
            // Told by the server only now.
            let house = &mut w.resource_mut::<Session>().listing.house;
            house.welcome = WELCOME.into();
        }),
        Wait(0.2),
        Shot("door-welcome"),
        // Its rules: only races, no heavy traffic or damage, no passwords, nothing to say or hear.
        Do(|w| {
            let house = &mut w.resource_mut::<Session>().listing.house;
            house.name = "The Nineteenth Hole".into();
            (house.voice, house.chat, house.passwords) = (false, false, false);
            (house.modes, house.traffic, house.damage) = (0b10, 0b011, 0b011);
        }),
        Click(Id::NewLobby, 0.5),
        Release,
        Shot("new-lobby-rules"),
        Click(Id::Create, 0.5),
        Release,
        Wait(1.2),
        Click(Id::Events, 0.5),
        Release,
        Check("only races are to choose from here", |w| {
            page(w) == Some(Page::Events) && matches!(focus(w), Some(Id::Event(e)) if e.mode == protocol::Mode::Race)
        }),
        Shot("events-race-only"),
        ESC,
        Click(Id::OpenRules, 0.5),
        Release,
        Click(Id::Density, 0.9),
        Release,
        Check("light traffic comes after medium where heavy is not allowed", |w| {
            w.resource::<Session>().room.as_ref().is_some_and(|r| r.setup.density == 0)
        }),
        Click(Id::Harm, 0.9),
        Release,
        Check("no damage comes after normal where brutal is not allowed", |w| {
            w.resource::<Session>().room.as_ref().is_some_and(|r| r.setup.harm == sim::Harm::Off)
        }),
        Shot("rules-of-the-house"),
        ESC,
        Key(KeyT),
        Check("there is no chat", |w| page(w) == Some(Page::Room) && focus(w) == Some(Id::OpenRules)),
        Shot("room-rules"),
        // As full as this page gets.
        Do(|w| {
            let mut session = w.resource_mut::<Session>();
            (session.house.chat, session.house.voice) = (true, true);
            session.house.name = "W".repeat(protocol::LOBBY_NAME_LENGTH);
            session.error = Some(protocol::Notice::NotHere.text().into());
        }),
        Wait(0.2),
        Shot("room-full"),
        ESC,
        ESC,
        Do(|w| w.resource_mut::<Session>().listing.house = default()),
        Click(Id::Name, 0.5),
        Release,
        // A lobby of my own, with nothing but a gamepad.
        DOWN,
        Pad(pad::A),
        Check("a new lobby has a page of its own", |w| {
            page(w) == Some(Page::NewLobby) && focus(w) == Some(Id::Create)
        }),
        Pad(pad::UP),
        Pad(pad::UP),
        Pad(pad::A),
        Check("a gamepad gets a keyboard on the screen", |w| page(w) == Some(Page::Board)),
        Pad(pad::A),
        Pad(pad::UP),
        Pad(pad::A),
        Pad(pad::DOWN),
        Pad(pad::DOWN),
        Pad(pad::RIGHT),
        Pad(pad::A),
        Check("letters are chosen one by one", |w| w.resource::<Menu>().lobby_name == "gtn"),
        Shot("board"),
        Click(Id::Erase, 0.5),
        Release,
        Click(Id::Done, 0.5),
        Release,
        Check("the keyboard goes away again", |w| {
            page(w) == Some(Page::NewLobby)
                && focus(w) == Some(Id::Password)
                && w.resource::<Menu>().lobby_name == "gt"
        }),
        Type("be"),
        Shot("new-lobby"),
        Click(Id::Eye, 0.5),
        Release,
        Type("er"),
        Check("the eye shows the password, and one goes on typing", |w| {
            let menu = w.resource::<Menu>();
            menu.reveal && menu.password == "beer" && focus(w) == Some(Id::Password)
        }),
        Shot("new-lobby-shown"),
        Key(ArrowRight),
        Check("the arrow leads to the eye as well", |w| focus(w) == Some(Id::Eye)),
        ENTER,
        Check("which hides it again", |w| !w.resource::<Menu>().reveal && focus(w) == Some(Id::Password)),
        ENTER,
        ENTER,
        Wait(1.2),
        Check("my lobby is open and locked", |w| {
            let room = w.resource::<Session>().room.as_ref();
            room.is_some_and(|r| r.name == "gt" && r.locked && r.host == r.you)
        }),
        Shot("room-locked"),
        Click(Id::Eye, 0.5),
        Release,
        Check("whoever opened it can read the password there", |w| {
            w.resource::<Menu>().reveal && w.resource::<Session>().password.as_ref().is_some_and(|p| p.0 == "beer")
        }),
        Shot("room-password"),
        ESC,
        ESC,
        // One that needs a password.
        Click(Id::Lobby(*b"DDDDD"), 0.5),
        Release,
        Check("a locked lobby asks for the password", |w| {
            page(w) == Some(Page::Locked) && focus(w) == Some(Id::Password)
        }),
        Type("ben"),
        ENTER,
        Wait(1.2),
        Check("a wrong password can be tried again", |w| {
            page(w) == Some(Page::Locked) && w.resource::<Menu>().password.is_empty()
        }),
        Type("beer"),
        Shot("locked"),
        ENTER,
        Wait(1.2),
        Check("the right one opens it", |w| page(w) == Some(Page::Room)),
        ESC,
        ESC,
        // One of the server's own, which starts by itself.
        Check("back at the lobby I came from", |w| focus(w) == Some(Id::Rejoin)),
        Click(Id::Lobby(*b"CCCCC"), 0.5),
        Release,
        Wait(1.2),
        Check("nobody is the host here", |w| {
            page(w) == Some(Page::Room) && focus(w) == Some(Id::Ready)
        }),
        Check("a bot sits here, and is ready", |w| {
            let room = w.resource::<Session>().room.clone();
            room.is_some_and(|r| r.players.iter().any(|p| p.bot && p.ready))
        }),
        ENTER,
        Wait(0.5),
        Shot("room-permanent"),
        Wait(4.0),
        Check("it starts once everyone is ready", |w| page(w).is_none()),
        Wait(3.5),
        Check("anyone can ask for another match", |w| {
            page(w) == Some(Page::Results) && focus(w) == Some(Id::Ready)
        }),
        Shot("results-permanent"),
        ESC,
        Check("the lobby is right behind the results", |w| page(w) == Some(Page::Room)),
        ESC,
        ESC,
        Check("and the way back into it is on top", |w| page(w) == Some(Page::Door) && focus(w) == Some(Id::Rejoin)),
        Shot("door-rejoin"),
        Click(Id::Rejoin, 0.2),
        Release,
        Wait(1.2),
        Check("one click and we are back", |w| {
            w.resource::<Session>().room.as_ref().is_some_and(|r| r.code == "CCCCC") && page(w) == Some(Page::Room)
        }),
        ESC,
        ESC,
        Click(Id::Code, 0.1),
        Release,
        Type("full"),
        ENTER,
        Check("connecting", |w| page(w) == Some(Page::Connecting)),
        Shot("connecting"),
        Wait(1.2),
        Check("a full room says so", |w| w.resource::<Session>().error.is_some()),
        Shot("door-error"),
        Do(|w| w.resource_mut::<Menu>().pocket = "golf.example.com#ACDE3".into()),
        Click(Id::PasteInvite, 0.5),
        Release,
        Check("an invite can be pasted", |w| {
            w.resource::<Menu>().code == "ACDE3" && settings(w).server == "golf.example.com" && focus(w) == Some(Id::Join)
        }),
        Shot("door-invite"),
        Do(|w| w.resource_mut::<Menu>().pocket = "elsewhere.example.com#ACDE3".into()),
        Click(Id::PasteInvite, 0.5),
        Release,
        Check("an invite to another server says so first", |w| {
            page(w) == Some(Page::Host) && focus(w) == Some(Id::Visit) && settings(w).server == "golf.example.com"
        }),
        Shot("door-invite-elsewhere"),
        ESC,
        Check("and can be left alone", |w| page(w) == Some(Page::Door) && settings(w).server == "golf.example.com"),
        Do(|w| w.resource_mut::<Menu>().code = "full".into()),
        Click(Id::Code, 0.1),
        Release,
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
        Check("the room knows which car I picked", |w| my_car(w) == Some(CarKind::Scooter)),
        Check("what was said is there to read", |w| w.resource::<Session>().chat.len() == 2),
        Do(|w| talks(w, 0)),
        Shot("room-guest"),
        Click(Id::CopyLobby, 0.5),
        Release,
        Check("an invite can be copied", |w| {
            let code = w.resource::<Session>().room.as_ref().map(|r| r.code.to_uppercase());
            code.is_some_and(|c| w.resource::<Menu>().pocket == format!("golf.example.com#{c}"))
        }),
        Shot("room-invite"),
        Click(Id::Person(1), 0.5),
        Release,
        Check("every player has a menu", |w| page(w) == Some(Page::Person) && focus(w) == Some(Id::Mute)),
        Shot("player-menu-guest"),
        Pad(pad::A),
        Check("a player can be muted, for good", |w| {
            let quiet = w.resource::<Session>().chat.iter().all(|l| l.from != 1);
            quiet && w.resource::<Voice>().gain(1) == 0.0 && settings(w).muted == [fake::code(1)]
        }),
        Shot("player-menu-muted"),
        ESC,
        Shot("room-muted"),
        Click(Id::Person(1), 0.5),
        Release,
        ENTER,
        Check("and heard again", |w| w.resource::<Voice>().gain(1) == 1.0 && settings(w).muted.is_empty()),
        ESC,
        // What they would like to play.
        Click(Id::Events, 0.5),
        Release,
        Check("a guest sees all events", |w| page(w) == Some(Page::Events) && matches!(focus(w), Some(Id::Event(_)))),
        Do(|w| {
            let wish = protocol::Event { mode: protocol::Mode::Race, road: sim::Road::CoastBends.index() };
            let mut session = w.resource_mut::<Session>();
            session.room.iter_mut().flat_map(|r| &mut r.players).filter(|p| p.id != 2).for_each(|p| p.suggests = Some(wish));
        }),
        Pad(pad::RIGHT),
        Pad(pad::A),
        Check("and suggests one", |w| {
            let room = w.resource::<Session>().room.as_ref();
            page(w) == Some(Page::Events) && room.is_some_and(|r| r.players[2].suggests.is_some())
        }),
        Shot("events-guest"),
        ESC,
        Click(Id::OpenRules, 0.5),
        Release,
        Check("the rules are there to read", |w| page(w) == Some(Page::Rules) && focus(w) == Some(Id::Back)),
        Shot("rules-guest"),
        ESC,
        Click(Id::Person(0), 0.5),
        Release,
        ESC,
        RIGHT,
        RIGHT,
        Check("left and right change how loud they are", |w| w.resource::<Voice>().gain(0) == 1.5),
        Shot("room-volumes"),
        Key(KeyT),
        Check("T leads to the chat", |w| focus(w) == Some(Id::Say)),
        Type("tea? or beer"),
        Shot("room-typing"),
        ENTER,
        Check("Enter sends it and stays there", |w| {
            let last = w.resource::<Session>().chat.last();
            last.is_some_and(|l| l.text == "tea? or beer" && l.from == 2) && focus(w) == Some(Id::Say)
        }),
        ENTER,
        // Without the line of whoever was muted for a while.
        Check("nothing is not sent", |w| w.resource::<Session>().chat.len() == 2),
        DOWN,
        UP,
        Click(Id::Ready, 0.5),
        Release,
        Check("ready", |w| {
            w.resource::<Session>().room.as_ref().is_some_and(|r| r.players[2].ready)
        }),
        ESC,
        Check("first Esc only points at Leave", |w| {
            page(w) == Some(Page::Room) && focus(w) == Some(Id::Leave)
        }),
        ESC,
        Check("second Esc leaves", |w| page(w) == Some(Page::Door)),
        Click(Id::NewLobby, 0.5),
        Release,
        Click(Id::Create, 0.5),
        Release,
        Wait(1.2),
        Check("in a room as the host", |w| focus(w) == Some(Id::StartMatch)),
        Click(Id::Car, 0.1),
        Release,
        Check("the room hears nothing of a locked car", |w| my_car(w) == Some(CarKind::Scooter)),
        // Past the others.
        Key(ArrowRight),
        Key(ArrowRight),
        Key(ArrowRight),
        Key(ArrowRight),
        Key(ArrowRight),
        Key(ArrowRight),
        Key(ArrowRight),
        Key(ArrowRight),
        Key(ArrowRight),
        Check("picking a car in the room tells everyone", |w| my_car(w) == Some(CarKind::Coupe)),
        Click(Id::Manual, 0.9),
        Release,
        Check("everyone picks their own gearbox in the room", |w| settings(w).manual),
        Shot("room-manual"),
        Click(Id::Manual, 0.9),
        Release,
        Check("and is back with the automatic", |w| !settings(w).manual),
        UP,
        Key(ArrowLeft),
        Key(ArrowLeft),
        Key(ArrowLeft),
        Key(ArrowLeft),
        Key(ArrowLeft),
        Key(ArrowLeft),
        Key(ArrowLeft),
        Key(ArrowLeft),
        Key(ArrowLeft),
        Key(ArrowLeft),
        Key(ArrowLeft),
        Key(ArrowLeft),
        Check("somebody new in a place is not muted", |w| w.resource::<Voice>().gain(1) == 1.0),
        Click(Id::Person(1), 0.5),
        Release,
        Shot("player-menu-host"),
        Click(Id::LetGo, 0.2),
        Release,
        Check("nobody is removed by one click", |w| {
            page(w) == Some(Page::Person) && w.resource::<Session>().room.as_ref().is_some_and(|r| r.players.len() == 3)
        }),
        Shot("player-menu-sure"),
        ESC,
        Do(|w| w.resource_mut::<Session>().room.iter_mut().for_each(|r| (r.players[1].ready, r.players[2].suggests) = (false, Some(protocol::Event { mode: protocol::Mode::Golf, road: 0 })))),
        Wait(0.2),
        Check("most are ready, so the host can count down", |w| focus(w).is_some_and(|f| f != Id::StartMatch)),
        Shot("room-countdown-offer"),
        Click(Id::Countdown, 0.2),
        Release,
        Wait(1.0),
        Check("everybody sees the seconds", |w| w.resource::<Session>().starts_in.is_some_and(|s| s < 9.5)),
        Shot("room-countdown"),
        Click(Id::Countdown, 0.2),
        Release,
        Check("and the host can stop it", |w| w.resource::<Session>().starts_in.is_none() && page(w) == Some(Page::Room)),
        Do(|w| w.resource_mut::<Session>().room.iter_mut().for_each(|r| r.players[1].ready = true)),
        Click(Id::OpenRules, 0.5),
        Release,
        Click(Id::Hear, 0.9),
        Release,
        Check("everyone can hear everyone clearly", |w| {
            w.resource::<Session>().room.as_ref().is_some_and(|r| r.hear == protocol::Hear::All)
        }),
        Shot("room-all-talk"),
        Click(Id::Hear, 0.9),
        Release,
        Check("the host picks who hears whom", |w| {
            w.resource::<Session>().room.as_ref().is_some_and(|r| r.hear == protocol::Hear::Nearby)
        }),
        Click(Id::Bots, 0.9),
        Release,
        Click(Id::Bots, 0.9),
        Release,
        Click(Id::Bots, 0.9),
        Release,
        Click(Id::Bots, 0.9),
        Release,
        Check("the host asks for a bot and says how good", |w| {
            let normal = protocol::Bots { count: 1, skill: protocol::Skill::Normal };
            w.resource::<Session>().room.as_ref().is_some_and(|r| r.bots == normal && r.players.iter().any(|p| p.bot))
        }),
        Click(Id::Density, 0.9),
        Release,
        Click(Id::Density, 0.9),
        Release,
        Check("a room can have an empty road", |w| {
            w.resource::<Session>().room.as_ref().is_some_and(|r| r.setup.density == crate::NO_TRAFFIC)
        }),
        Click(Id::Density, 0.9),
        Release,
        Click(Id::Density, 0.9),
        Release,
        Click(Id::Pattern, 0.9),
        Release,
        Check("the host wants other traffic each time", |w| !settings(w).same_traffic),
        Shot("rules-host"),
        ESC,
        Shot("room-host"),
        Click(Id::Events, 0.5),
        Release,
        Shot("events-host"),
        ESC,
        Click(Id::StartMatch, 0.5),
        Release,
        Check("so this match has its own", |w| {
            w.resource::<Session>().room.as_ref().is_some_and(|r| r.setup.seed != 4821 && r.setup.density == 1)
        }),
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
        Click(Id::Person(1), 0.5),
        Release,
        Check("the menu of a player is there in a match too", |w| page(w) == Some(Page::Person) && focus(w) == Some(Id::Mute)),
        Shot("player-menu-pause"),
        ESC,
        ESC,
        Key(KeyCode::Digit2),
        Check("one key says something ready-made", |w| {
            w.resource::<Session>().chat.last().is_some_and(|l| l.text == protocol::PHRASES[1])
        }),
        Do(|w| w.resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyW)),
        ENTER,
        Check("Enter opens the chat on the road", |w| {
            w.resource::<Chat>().open && w.resource::<Chat>().text.is_empty()
        }),
        Type("ben"),
        Check("typing keeps the gas down and does nothing else", |w| {
            let drive = w.resource::<Controls>().drive;
            w.resource::<Chat>().text == "ben" && drive.throttle == 1.0 && !drive.shift_up && page(w).is_none()
        }),
        Do(|w| talks(w, 1)),
        Shot("chat-online"),
        ESC,
        Check("Esc closes only the chat", |w| !w.resource::<Chat>().open && page(w).is_none()),
        ENTER,
        ENTER,
        Check("what was typed is still there to send", |w| {
            w.resource::<Session>().chat.last().is_some_and(|l| l.text == "ben")
        }),
        Do(|w| w.resource_mut::<ButtonInput<KeyCode>>().release_all()),
        ENTER,
        Type("r"),
        Do(over_and_out),
        Wait(1.5),
        Check("results", |w| page(w) == Some(Page::Results)),
        Check("a sentence begun on the road goes on at the results", |w| {
            focus(w) == Some(Id::Say) && w.resource::<Chat>().text == "r"
        }),
        Key(Backspace),
        DOWN,
        Wait(3.0),
        UP,
        UP,
        UP,
        Check("winning against a person earns something", |w| settings(w).bought.iter().any(|b| b == "number")),
        Do(|w| w.resource_mut::<crate::feats::News>().0.extend(shop::find("move_swing"))),
        Wait(1.0),
        Shot("results-golf"),
        Check("a match that was played is kept", |w| settings(w).recent.len() == 1),
        Click(Id::Else, 0.2),
        Release,
        Check("something else leads to the events", |w| {
            page(w) == Some(Page::Events) && w.resource::<Session>().status == Status::Lobby
        }),
        Shot("events-after-match"),
        Click(Id::Event(protocol::Event { mode: protocol::Mode::Race, road: sim::Road::MidnightSpiral.index() }), 0.5),
        Release,
        Check("one click picks course and mode", |w| {
            let room = w.resource::<Session>().room.as_ref();
            page(w) == Some(Page::Room) && room.is_some_and(|r| (r.setup.mode, r.setup.road) == (Mode::Race, sim::Road::MidnightSpiral))
        }),
        Shot("room-others-at-results"),
        Wait(4.0),
        Check("everybody is back from the results", |w| {
            w.resource::<Session>().room.as_ref().is_some_and(|r| r.players.iter().all(|p| !p.reading))
        }),
        Click(Id::Events, 0.5),
        Release,
        Click(Id::Event(protocol::Event { mode: protocol::Mode::Race, road: sim::Road::CarMeet.index() }), 0.5),
        Release,
        Wait(3.0),
        Check("a meet begins without anybody being ready", |w| {
            page(w).is_none() && game(w).world.is_meet() && w.resource::<Session>().status == Status::Playing
        }),
        ESC,
        Wait(0.5),
        Check("its code is in the menu", |w| page(w) == Some(Page::Pause)),
        Shot("meet-online-pause"),
        ESC,
        Do(|w| w.resource_mut::<Session>().status = Status::Lobby),
        Wait(1.0),
        Check("and it leads back to the lobby", |w| page(w) == Some(Page::Room)),
        Click(Id::Events, 0.5),
        Release,
        Click(Id::Event(protocol::Event { mode: protocol::Mode::Race, road: 0 }), 0.5),
        Release,
        // As if we had come during their match, with the longest names and many wins.
        Do(|w| {
            let mut session = w.resource_mut::<Session>();
            session.waiting = true;
            let players = session.room.iter_mut().flat_map(|r| &mut r.players);
            for p in players.skip(1) {
                (p.playing, p.wins, p.name) = (true, 88, "WWWWWWWWWWWWWWWW".into());
            }
        }),
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Watch)),
        Wait(0.3),
        Shot("room-during-match"),
        Pad(pad::A),
        Check("whoever comes during a match can watch it", |w| w.resource::<Session>().watching && page(w).is_none()),
        ESC,
        Shot("pause-watching"),
        Click(Id::Unwatch, 0.5),
        Release,
        Check("and goes back to the lobby at any time", |w| page(w) == Some(Page::Room) && !w.resource::<Session>().watching),
        Do(|w| {
            let mut session = w.resource_mut::<Session>();
            session.waiting = false;
            session.room.iter_mut().flat_map(|r| &mut r.players).for_each(|p| p.playing = false);
        }),
        Click(Id::StartMatch, 0.1),
        Release,
        Check("a race starts", |w| game(w).world.mode == Mode::Race && page(w).is_none()),
        Wait(1.0),
        Do(over_and_out),
        Wait(1.5),
        Shot("results-race"),
        Click(Id::Again, 0.2),
        Release,
        Check("the same again makes the host ready in the lobby", |w| {
            let room = w.resource::<Session>().room.as_ref();
            page(w) == Some(Page::Room) && room.is_some_and(|r| r.players[0].ready && r.setup.mode == Mode::Race)
        }),
        Key(KeyCode::F12),
        Wait(1.5),
        Shot("picture-saved"),
        Key(KeyCode::F12),
        Wait(1.5),
        Check("F12 saves pictures, one after the other", |w| {
            let folder = std::path::Path::new(&w.resource::<Script>().folder).join("pictures");
            let size = |n: u32| std::fs::metadata(folder.join(format!("Zoomer {n}.png"))).map_or(0, |m| m.len());
            size(1) > 100_000 && size(2) > 100_000
        }),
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
        Do(|w| fake::comes(w, fake::BRUNO, "Bruno", protocol::Spot::Menu)),
        Do(|w| fake::invites(w, fake::MIKA, "Tea and slices")),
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
            // The matches before this have paid some.
            w.resource_mut::<Settings>().style_points = 0;
            let mut g = w.resource_mut::<Game>();
            g.world.style = 1261.0;
            g.tally = crate::finale::Tally { near: 600.0, cut: 300.0, drift: 361.0, ..default() };
            g.world.phase = Phase::Done;
        }),
        Do(press_a),
        Check("a press on the line does not start over", |w| {
            game(w).world.phase == Phase::Done
        }),
        Do(let_go),
        Shot("finish-line"),
        Check("points that the bot drove for are not saved", |w| settings(w).style_points == 0),
        Wait(0.6),
        Do(press_a),
        Check("A skips the slow motion", |w| {
            game(w).world.phase == Phase::Done
                && game(w).finale.is_some_and(|f| f.is_over())
        }),
        Do(let_go),
        Shot("finish"),
        // Every kind of badge, the best one also as it lands.
        Do(|w| ranks(w, 1, 1)),
        Wait(0.6),
        Shot("badge-1-lands"),
        Wait(1.5),
        Shot("badge-1"),
        Do(|w| ranks(w, 2, 14)),
        Wait(1.0),
        Shot("badge-2"),
        Do(|w| ranks(w, 3, 3)),
        Wait(4.0),
        Shot("badge-3"),
        Do(|w| ranks(w, 7, 128)),
        Wait(1.0),
        Shot("badge-7"),
        Do(|w| ranks(w, 123, 997)),
        Wait(1.0),
        Shot("badge-123"),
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
            let kind = crate::bests::Kind::of(&game(w).world, game(w).density);
            w.resource_mut::<Settings>().bests.note(kind, 45_312);
            let mut g = w.resource_mut::<Game>();
            (g.world.style, g.world.strokes) = (28_888.0, 28);
            (g.world.combo, g.world.combo_left) = (28, 3.0);
            (g.world.car.speed, g.world.played) = (88.0, 188 * sim::TICK_RATE);
        }),
        Wait(0.5),
        Shot("hud-widest"),
        Wait(0.6),
        Check("a long combo earns something", |w| settings(w).bought.iter().any(|b| b == "eyes_shield")),
        Check("and says so when the round is over", |w| !w.resource::<crate::feats::News>().0.is_empty()),
        Do(|w| {
            w.resource_mut::<Settings>().units = crate::settings::Units::Standard;
            let mut g = w.resource_mut::<Game>();
            g.world.style = 5300.0;
            g.tally = crate::finale::Tally { near: 5000.0, cut: 0.0, drift: 0.0, ..default() };
            g.world.strokes = 4;
            g.world.ball.pos = sim::Vec3 { x: 1.0, y: sim::BALL_RADIUS, s: sim::COURSE_LENGTH - 3.0 };
            g.world.ball.vel = sim::Vec3 { x: 0.0, y: 0.0, s: 14.0 };
            g.world.phase = Phase::Done;
        }),
        // Lines that are still on their way in reach over the edge of the card.
        Wait(0.5),
        Shot("finish-hole"),
        Wait(5.0),
        Check("style points are saved once", |w| settings(w).style_points == 5300),
        Do(|w| w.resource_mut::<crate::feats::News>().0.extend(shop::find("move_swing"))),
        Wait(1.0),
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
        // On a busy computer it may still be running, and A would only skip the rest.
        Do(|w| w.resource_mut::<Game>().finale.iter_mut().for_each(|f| f.age = f.length())),
        Wait(0.5),
        Pad(pad::A),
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
        Click(Id::OpenBoards, 0.3),
        Release,
        Do(|w| {
            let mut boards = w.resource_mut::<Boards>();
            (boards.choice.road, boards.choice.mode, boards.choice.class) = (sim::Road::CutUp, Mode::Race, Class::Cars);
        }),
        Click(Id::Mode, 0.95),
        Release,
        Check("Downhill has a board after Cut Up", |w| w.resource::<Boards>().query().board.is_valid() && w.resource::<Boards>().choice.road == sim::Road::Downhill),
        Wait(0.3),
        Shot("records-downhill"),
        ESC,
        Wait(0.5),
    ]
}

/// Every way in which a round played alone can end, from the main menu and back.
fn ends() -> Vec<Step> {
    use KeyCode::{ArrowDown, ArrowRight, ArrowUp, Enter, Escape, KeyR, KeyW};
    use crate::boards::Fate;
    use protocol::{Unfit, Verdict};
    const READY: fn(&World) -> bool = |w| page(w) == Some(Page::Finish) && crate::results::is_ready(game(w)) && focus(w) == Some(Id::Restart);
    vec![
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            (s.server, s.solo, s.units) = ("golf.example.com".into(), crate::MatchSetup::default(), default());
        }),
        Click(Id::Solo, 0.5),
        Release,
        Click(Id::Start, 0.5),
        Release,
        Wait(0.5),
        // A race, better than ever.
        Do(|w| ends_with(w, End { before: Some(2.4), fate: counts(true, (4, 41), (12, 230)), above: Some((3, "Mika", 1.8)), ..default() })),
        Wait(0.75),
        Shot("end-line"),
        Wait(0.6),
        Shot("end-cut"),
        Wait(5.0),
        Check("the end of a round has buttons, and Go again comes first", READY),
        Check("and nothing is paused behind them", |w| !w.resource::<Menu>().open && !game(w).paused),
        Shot("end-race-best"),
        Key(ArrowDown),
        Check("down is the next course", |w| focus(w) == Some(Id::NextCourse)),
        Pad(pad::DOWN),
        Pad(pad::RIGHT),
        Check("beside the leaderboard is the clip", |w| focus(w) == Some(Id::SaveClip)),
        Pad(pad::RIGHT),
        Check("and then the menu", |w| focus(w) == Some(Id::QuitToMenu)),
        Shot("end-focus"),
        // The dial of a wheel.
        Pad(22),
        Pad(22),
        Pad(22),
        Pad(22),
        Check("and up again with a wheel", |w| focus(w) == Some(Id::Restart)),
        Pad(23),
        Check("one press goes again", |w| page(w).is_none() && game(w).world.phase != Phase::Done && game(w).mark.is_none()),
        // Skipped.
        Do(|w| ends_with(w, End { before: Some(-3.1), fate: counts(false, (4, 41), (12, 230)), above: Some((3, "Mika", 6.4)), style: [0.0, 0.0, 640.0], ..default() })),
        Wait(0.9),
        Key(Enter),
        Check("a press while the film runs brings everything", READY),
        Shot("end-race-slower"),
        Key(KeyW),
        Key(ArrowDown),
        Check("around the end and back", |w| focus(w) == Some(Id::Restart)),
        Key(Enter),
        Check("and the next one goes again", |w| page(w).is_none()),
        Do(|w| ends_with(w, End::default())),
        Wait(0.3),
        Key(KeyR),
        Check("R goes again at any time", |w| game(w).world.phase != Phase::Done),
        // The first one ever.
        Do(|w| ends_with(w, End { road: sim::Road::RoughSide, fate: Fate::Kept, tip: true, ..default() })),
        Wait(6.0),
        Shot("end-first"),
        Do(|w| ends_with(w, End { before: Some(-0.4), fate: Fate::Kept, style: [812.0, 0.0, 0.0], ..default() })),
        Wait(6.0),
        Shot("end-waiting"),
        Do(|w| ends_with(w, End { time: 901, ..default() })),
        Wait(6.0),
        Shot("end-too-long"),
        Do(|w| ends_with(w, End { road: sim::Road::RoughSide, before: Some(-12.6), prize: Some(CarKind::ShotCaller), fate: Fate::Said(Verdict::Waiting(3)), ..default() })),
        Wait(6.0),
        Shot("end-car-won"),
        Do(|w| w.resource_mut::<crate::feats::News>().0.extend(shop::find("blast_kraken"))),
        Wait(0.5),
        Check("what was unlocked is on the card", |w| game(w).earned.len() == 1 && w.resource::<crate::feats::News>().0.is_empty()),
        Shot("end-unlocked"),
        // Unlocked on the road, and then over the line as in a real round.
        Do(|w| {
            ends_with(w, End::default());
            let mut g = w.resource_mut::<Game>();
            g.recorder = None;
            g.world.phase = Phase::Playing;
            w.resource_mut::<crate::feats::News>().0.extend(shop::find("move_swing"));
        }),
        Wait(1.0),
        Check("what was unlocked while driving waits for the card", |w| {
            game(w).world.phase == Phase::Done && game(w).earned.iter().any(|i| i.key == "move_swing")
        }),
        Do(|w| ends_with(w, End { mode: Mode::Golf, time: 143, strokes: 11, before: Some(4.0), style: [2600.0, 1400.0, 1300.0], ..default() })),
        Wait(1.2),
        Shot("end-golf-hole"),
        Wait(5.0),
        Shot("end-golf"),
        // Everything as long as it gets.
        Do(|w| {
            ends_with(w, End {
                mode: Mode::Golf,
                road: sim::Road::RoughSide,
                time: 888,
                strokes: 88,
                before: Some(-288.8),
                style: [88_888.0, 88_888.0, 88_888.0],
                fate: counts(true, (288, 300), (997, 1000)),
                above: Some((287, "WWWWWWWWWWWWWWWW", 288.8)),
                prize: Some(CarKind::ShotCaller),
                ..default()
            });
            let longest = shop::ITEMS.iter().max_by_key(|i| i.name.len());
            w.resource_mut::<Game>().earned.extend(longest.into_iter().chain(shop::find("shark")));
            w.resource_mut::<Settings>().style_points = 88_888_888;
            w.resource_mut::<Boards>().rode = true;
        }),
        Wait(6.0),
        Shot("end-longest"),
        Do(|w| {
            ends_with(w, End {
                mode: Mode::Golf,
                road: sim::Road::RoughSide,
                time: 888,
                strokes: 88,
                before: Some(288.8),
                style: [88_888.0, 88_888.0, 88_888.0],
                fate: Fate::Said(Verdict::Refused(Unfit::Untrue)),
                above: Some((287, "WWWWWWWWWWWWWWWW", 288.8)),
                tip: true,
                ..default()
            });
        }),
        Wait(6.0),
        Shot("end-longest-tip"),
        // Escape, and on from there.
        Key(Escape),
        Check("Escape is the pause menu", |w| page(w) == Some(Page::Pause)),
        Key(Escape),
        Check("and back to the buttons", READY),
        Key(ArrowDown),
        Key(Enter),
        Wait(0.5),
        Check("the next course starts at once, with all else the same", |w| {
            let g = game(w);
            page(w).is_none() && g.road == sim::Road::MidnightSpiral && g.mode == Mode::Golf && !g.bot && settings(w).solo.road == g.road
        }),
        Do(|w| ends_with(w, End { road: sim::Road::BeachBoulevard, ..default() })),
        Wait(6.0),
        Click(Id::NextCourse, 0.5),
        Release,
        Wait(0.5),
        Check("after it comes the quarry, as the nine holes are a mode of their own", |w| {
            game(w).road == sim::Road::QuarryDrop && game(w).mode == Mode::Race && game(w).density == 1
        }),
        Do(|w| ends_with(w, End { road: sim::Road::QuarryDrop, ..default() })),
        Wait(6.0),
        Click(Id::NextCourse, 0.5),
        Release,
        Wait(0.5),
        Check("and then the film studio", |w| page(w).is_none() && game(w).road == sim::Road::MovieStudio),
        Do(|w| ends_with(w, End { road: sim::Road::MovieStudio, ..default() })),
        // The credits make this one longer too.
        Wait(11.0),
        Click(Id::NextCourse, 0.5),
        Release,
        Wait(0.5),
        Check("and then the airport", |w| page(w).is_none() && game(w).road == sim::Road::FinalApproach),
        Do(|w| ends_with(w, End { road: sim::Road::FinalApproach, ..default() })),
        Wait(6.0),
        Click(Id::NextCourse, 0.5),
        Release,
        Wait(0.5),
        Check("and then the first", |w| page(w).is_none() && game(w).road == sim::Road::LongDrive),
        Do(|w| ends_with(w, End::default())),
        Wait(6.0),
        Click(Id::ThisBoard, 0.5),
        Release,
        Wait(0.5),
        Check("the leaderboard is the one of this round", |w| {
            let c = w.resource::<Boards>().choice;
            page(w) == Some(Page::Records) && c.mode == Mode::Race && c.road == sim::Road::LongDrive && c.density == 1 && c.class == Class::of(settings(w).car.index())
        }),
        Key(Escape),
        Check("and home from there", |w| page(w) == Some(Page::Main) && game(w).bot),
        Key(ArrowUp),
        Key(ArrowRight),
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Solo)),
        Wait(0.5),
    ]
}

/// What the drive of the day has to leave alone.
#[derive(Resource, PartialEq)]
struct Own(crate::MatchSetup, CarKind, crate::bests::Bests, Vec<crate::MatchSetup>);

impl Own {
    fn of(s: &Settings) -> Self {
        Self(s.solo, s.car, s.bests.clone(), s.recent.clone())
    }
}

/// Over the line in the drive of the day, so that it pays. The end comes in a later frame.
fn crosses(w: &mut World, seconds: u32) {
    let mut g = w.resource_mut::<Game>();
    g.world.played = seconds * sim::TICK_RATE;
    g.world.clock = seconds as f32;
    g.staged.push(sim::Event::Finished);
}

/// The round is still the one that everybody has today.
fn is_the_same(w: &World) -> bool {
    let g = game(w);
    let Some(d) = g.daily else { return false };
    let seed = w.resource::<Boards>().layout_of(d.week).map(|l| l.seed(d.road, d.card.mode, d.card.density));
    Some(g.seed) == seed && (g.road, g.mode, g.density) == (d.road, d.card.mode, usize::from(d.card.density)) && g.world.car.kind == d.card.car
}

fn paid_today(w: &World) -> bool {
    game(w).finale.is_some_and(|f| f.parts().contains(&("today's drive", 500)))
}

/// The drive of the day, from the main menu and back.
fn today() -> Vec<Step> {
    use KeyCode::{ArrowDown, ArrowUp, Enter, Escape, KeyM, KeyN, KeyR, KeyT, KeyV, KeyX};
    fn at(w: &mut World, day: u64) {
        w.resource_mut::<Boards>().clock = Some(FRIDAY + day * DAY);
    }
    fn counts_today(w: &World) -> bool {
        w.resource::<Boards>().today(&w.resource::<Menu>().today, settings(w), false).is_ok()
    }
    let mut steps = vec![
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            (s.server, s.car, s.units, s.daily, s.shown) = ("golf.example.com".into(), CarKind::Coupe, default(), default(), default());
            s.solo = crate::MatchSetup { mode: Mode::Golf, road: sim::Road::RoughSide, density: 0, ..default() };
            let own = Own::of(&s);
            w.insert_resource(own);
            let mut menu = w.resource_mut::<Menu>();
            // Players don't see it yet.
            (menu.dailies, menu.focus) = (true, Some(Id::Solo));
        }),
        Key(ArrowDown),
        Check("the drive of the day is right below solo play", |w| focus(w) == Some(Id::Today)),
        Shot("main-today"),
        Key(Enter),
        Wait(0.3),
        Check("its page opens on Start, with its own car", |w| {
            let menu = w.resource::<Menu>();
            page(w) == Some(Page::Today) && focus(w) == Some(Id::StartToday) && menu.today.card.name == "Flat out" && menu.car(settings(w)) == (CarKind::Scooter, false)
        }),
        Check("and it counts", counts_today),
        Wait(3.5),
        Check("its course is behind the menu", |w| game(w).world.road == sim::Road::LongDrive && game(w).world.mode == Mode::Race),
        Shot("today"),
        Do(|w| w.resource_mut::<Settings>().server.clear()),
        Wait(0.3),
        Check("without a server it is just for fun", |w| !counts_today(w)),
        Shot("today-no-server"),
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            (s.server, s.shown) = ("golf.example.com".into(), identity::boards::Shown::Off);
        }),
        Wait(0.3),
        Check("and for those who left the boards", |w| !counts_today(w)),
        Shot("today-left"),
        Do(|w| w.resource_mut::<Settings>().shown = default()),
        // Midnight, with the page open. The widest name.
        Do(|w| at(w, 1)),
        Wait(1.0),
        Check("a new day brings a new drive", |w| page(w) == Some(Page::Today) && w.resource::<Menu>().today.card.name == "Muscle memory"),
        Wait(3.0),
        Shot("today-widest"),
        Do(|w| at(w, 4)),
        Wait(1.0),
        Check("some cars are lent", |w| !settings(w).owns(w.resource::<Menu>().today.card.car)),
        Wait(3.0),
        Shot("today-lent"),
        Do(|w| at(w, 0)),
        Wait(1.0),
        Click(Id::TodayBoard, 0.5),
        Release,
        Wait(0.3),
        Check("its board is that of the week with the same car", |w| {
            let c = w.resource::<Boards>().choice;
            page(w) == Some(Page::Records) && c.class == Class::One(CarKind::Scooter.index()) && c.road == sim::Road::LongDrive && c.mode == Mode::Race && c.ago == Some(0)
        }),
        Shot("today-board"),
        Key(Escape),
        Wait(0.3),
        Check("and home from there, to the same place", |w| page(w) == Some(Page::Main) && focus(w) == Some(Id::Today)),
        Key(Enter),
        Wait(0.3),
        Key(Enter),
        Wait(1.0),
        Check("one press starts it, from the introduction on", |w| {
            page(w).is_none() && game(w).intro().is_some() && !game(w).bot && is_the_same(w)
        }),
        Shot("today-intro"),
        Key(Enter),
        Wait(0.5),
        Check("which can be skipped", |w| game(w).intro().is_none() && is_the_same(w)),
        Wait(3.5),
    ];
    for key in [KeyN, KeyT, KeyM, KeyV, KeyX] {
        steps.extend([Key(key), Wait(0.3), Check("nothing about it can be changed on the road", is_the_same)]);
    }
    steps.extend([
        Shot("today-same"),
        Do(|w| crosses(w, 98)),
        Do(over_and_out),
        Wait(6.0),
        Check("the first finish pays", paid_today),
        Check("and is the best of the day", |w| {
            let best = settings(w).daily.best(20_812);
            best.is_some_and(|b| b.abs_diff(98 * sim::TICK_RATE) < sim::TICK_RATE) && game(w).mark.is_some_and(|m| m.before.is_none())
        }),
        Shot("today-end-first"),
        Do(|w| {
            let mut boards = w.resource_mut::<Boards>();
            boards.pretend_end(counts(true, (12, 41), (57, 230)), Some((2, "W".repeat(16), 9_000)));
            boards.among = Some((3, 9));
        }),
        Wait(0.5),
        Shot("today-end-place"),
        Key(ArrowDown),
        Check("no other course comes after it", |w| focus(w) == Some(Id::ThisBoard)),
        Key(ArrowUp),
        Key(Enter),
        Wait(4.0),
        Check("again is the same drive", |w| page(w).is_none() && game(w).world.phase != Phase::Done && is_the_same(w)),
        Key(KeyR),
        Wait(4.0),
        Check("also with its key", is_the_same),
        Do(|w| crosses(w, 110)),
        Do(over_and_out),
        Do(|w| {
            let mut boards = w.resource_mut::<Boards>();
            boards.pretend_end(counts(false, (12, 41), (57, 230)), None);
            boards.among = Some((3, 9));
        }),
        Wait(6.0),
        Check("the second finish pays nothing more, and the best stays", |w| {
            let best = settings(w).daily.best(20_812);
            !paid_today(w) && best.is_some_and(|b| b < 100 * sim::TICK_RATE) && game(w).mark.is_some_and(|m| m.before == best)
        }),
        Check("what the player has set up, drives and did best is as it was", |w| *w.resource::<Own>() == Own::of(settings(w))),
        Shot("today-end-again"),
        Click(Id::ThisBoard, 0.5),
        Release,
        Wait(0.5),
        Check("from there its board opens too", |w| page(w) == Some(Page::Records) && w.resource::<Boards>().choice.class == Class::One(CarKind::Scooter.index())),
        Key(Escape),
        Wait(0.5),
        Check("back from the drive of the day", |w| page(w) == Some(Page::Main) && game(w).bot && game(w).daily.is_none()),
        Shot("main-today-done"),
        Do(|w| {
            let mut boards = w.resource_mut::<Boards>();
            boards.pretend_end(default(), None);
            boards.among = None;
            let mut s = w.resource_mut::<Settings>();
            (s.daily, s.solo) = default();
            let mut menu = w.resource_mut::<Menu>();
            (menu.dailies, menu.focus) = (false, Some(Id::Solo));
        }),
        Wait(0.5),
    ]);
    steps
}

/// The page for solo play with every course, at three places along each. The pictures on the cards of the events are cut from these.
fn courses() -> Vec<Step> {
    macro_rules! course {
        ($road:ident, $name:literal) => {
            [Do(|w| {
                let mut s = w.resource_mut::<Settings>();
                s.solo = crate::MatchSetup { road: sim::Road::$road, ..default() };
            }), Wait(4.0), Shot(concat!($name, "-1")), Wait(6.0), Shot(concat!($name, "-2")), Wait(6.0), Shot(concat!($name, "-3"))]
        };
    }
    let mut steps = vec![Click(Id::Solo, 0.5), Release];
    steps.extend(course!(LongDrive, "long-drive"));
    steps.extend(course!(CoastBends, "coast-bends"));
    steps.extend(course!(RoughSide, "rough-side"));
    steps.extend(course!(MidnightSpiral, "midnight-spiral"));
    steps.extend(course!(BeachBoulevard, "beach-boulevard"));
    steps.extend(course!(PuttPalace, "putt-palace"));
    steps.extend(course!(CutUp, "cut-up"));
    steps.extend(course!(QuarryDrop, "quarry-drop"));
    steps.extend(course!(MovieStudio, "movie-studio"));
    steps.extend(course!(FinalApproach, "final-approach"));
    steps.extend(course!(DivotDowns, "divot-downs"));
    steps.extend(course!(BunkerHill, "bunker-hill"));
    steps.extend(course!(Downhill, "downhill"));
    steps
}

/// From the main menu and back.
/// The page about how a car stands, from where one picks the car, and from the shop.
fn tuning() -> Vec<Step> {
    const ENTER: Step = Key(KeyCode::Enter);
    const ESC: Step = Key(KeyCode::Escape);
    const RIGHT: Step = Key(KeyCode::ArrowRight);
    const DOWN: Step = Key(KeyCode::ArrowDown);
    fn stands(w: &World, car: CarKind) -> (u8, u8) {
        let tune = settings(w).looks.of(car).tune();
        (tune.height, tune.camber)
    }
    fn drives(w: &mut World, car: CarKind) {
        w.resource_mut::<Settings>().car = car;
    }
    fn on(w: &World, car: CarKind) -> Tires {
        settings(w).looks.of(car).tune().tires()
    }
    vec![
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            (s.unlocked, s.car) = (CarKind::GARAGE.to_vec(), CarKind::Coupe);
            s.looks = default();
            s.solo = default();
        }),
        Click(Id::Solo, 0.5),
        Release,
        Click(Id::OpenTuning, 0.5),
        Release,
        Check("tuning has a page of its own", |w| page(w) == Some(Page::Tuning) && focus(w) == Some(Id::Tires)),
        Wait(0.5),
        Shot("tuning-tires-street"),
        RIGHT,
        Wait(0.5),
        Shot("tuning-tires-slick"),
        RIGHT,
        Wait(0.5),
        Shot("tuning-tires-drift"),
        RIGHT,
        Wait(0.5),
        Check("three steps to the coarsest", |w| on(w, CarKind::Coupe) == Tires::OffRoad),
        Shot("tuning-tires-offroad"),
        DOWN,
        Wait(0.5),
        Check("then how high it stands", |w| focus(w) == Some(Id::Height)),
        Shot("tuning-stock"),
        RIGHT,
        Check("the car comes down one step", |w| stands(w, CarKind::Coupe) == (1, 0)),
        RIGHT,
        Wait(0.5),
        Shot("tuning-height"),
        Pad(pad::DOWN),
        Pad(pad::RIGHT),
        Pad(pad::RIGHT),
        Check("a gamepad does the same for the wheels", |w| stands(w, CarKind::Coupe) == (2, 2) && focus(w) == Some(Id::Camber)),
        Wait(0.5),
        Shot("tuning-camber"),
        DOWN,
        Wait(0.5),
        Check("the picture stays with the wheels", |w| w.resource::<Menu>().tunes(settings(w)) == Some(crate::tread::Topic::Camber)),
        ENTER,
        Check("back to stock", |w| stands(w, CarKind::Coupe) == (0, 0) && on(w, CarKind::Coupe) == Tires::Street && focus(w) == Some(Id::Tires)),
        RIGHT,
        DOWN,
        RIGHT,
        Click(Id::Camber, 0.95),
        Release,
        Check("a click on the arrow does it too", |w| stands(w, CarKind::Coupe) == (1, 1)),
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Car)),
        RIGHT,
        Check("each car has its own", |w| settings(w).car != CarKind::Coupe && stands(w, settings(w).car) == (0, 0) && stands(w, CarKind::Coupe) == (1, 1)),
        Check("and its own tires", |w| on(w, settings(w).car) == Tires::Street && on(w, CarKind::Coupe) == Tires::Slick),
        Do(|w| {
            drives(w, CarKind::Coupe);
            w.resource_mut::<Menu>().focus = Some(Id::Height);
        }),
        RIGHT,
        RIGHT,
        Check("a coupe can't be lifted", |w| stands(w, CarKind::Coupe).0 == 0),
        RIGHT,
        Do(|w| {
            drives(w, CarKind::Pickup);
            w.resource_mut::<Menu>().focus = Some(Id::Height);
        }),
        Key(KeyCode::ArrowLeft),
        Wait(0.5),
        Check("a pickup can", |w| stands(w, CarKind::Pickup).0 == Tune::LIFTED),
        Shot("tuning-lifted"),
        DOWN,
        RIGHT,
        RIGHT,
        Wait(0.5),
        Shot("tuning-lifted-camber"),
        Do(|w| {
            drives(w, CarKind::GolfCart);
            w.resource_mut::<Menu>().focus = Some(Id::Height);
        }),
        Key(KeyCode::ArrowLeft),
        Wait(0.5),
        Check("and a golf cart", |w| stands(w, CarKind::GolfCart).0 == Tune::LIFTED),
        Shot("tuning-lifted-cart"),
        Do(|w| {
            drives(w, CarKind::ShotCaller);
            w.resource_mut::<Menu>().focus = Some(Id::Car);
        }),
        Wait(0.5),
        Check("the lowest one has only its wheels", |w| !w.resource::<Menu>().order.contains(&Id::Height) && w.resource::<Menu>().order.contains(&Id::Camber)),
        Shot("tuning-lowest"),
        Do(|w| drives(w, CarKind::from_index(sim::CarKind::GARAGE.iter().find(|c| c.is_bike()).map_or(0, |c| c.index())))),
        Wait(0.5),
        Check("a motorcycle has nothing", |w| !w.resource::<Menu>().order.iter().any(|i| matches!(i, Id::Tires | Id::Height | Id::Camber | Id::Stock))),
        Shot("tuning-bike"),
        Do(|w| drives(w, CarKind::Coupe)),
        ESC,
        Check("and back to the round", |w| page(w) == Some(Page::Setup) && focus(w) == Some(Id::OpenTuning)),
        Wait(0.5),
        Shot("tuning-setup"),
        ESC,
        Click(Id::Shop, 0.5),
        Release,
        Shot("tuning-shop"),
        Click(Id::OpenTuning, 0.5),
        Release,
        DOWN,
        RIGHT,
        Wait(0.5),
        Check("from the shop as well", |w| page(w) == Some(Page::Tuning) && stands(w, CarKind::Coupe) == (2, 1)),
        ESC,
        Check("and back to the shop", |w| page(w) == Some(Page::Shop)),
        ESC,
    ]
}

fn cut_up() -> Vec<Step> {
    const ENTER: Step = Key(KeyCode::Enter);
    vec![
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            s.cut_up_best = 0;
            // The same car in every part of the walk.
            s.car = sim::CarKind::Coupe;
            s.solo = crate::MatchSetup { mode: Mode::Golf, road: sim::Road::RoughSide, weather: sim::Forecast::Rain, density: 0, ..default() };
        }),
        Click(Id::Solo, 0.5),
        Release,
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Mode)),
        Key(KeyCode::ArrowRight),
        Key(KeyCode::ArrowRight),
        Key(KeyCode::ArrowRight),
        Wait(4.0),
        Check("Cut Up is the mode after the race, and brings its road", |w| settings(w).solo.is_cut_up() && game(w).world.is_cut_up()),
        Shot("cut-up-setup"),
        Key(KeyCode::ArrowRight),
        Key(KeyCode::ArrowRight),
        Key(KeyCode::ArrowRight),
        Key(KeyCode::ArrowRight),
        Check("and after it, Getaway, Downhill and the meet everything is as it was", |w| {
            let s = settings(w).solo;
            (s.mode, s.road, s.weather, s.density) == (Mode::Golf, sim::Road::RoughSide, sim::Forecast::Rain, 0)
        }),
        Key(KeyCode::ArrowLeft),
        Key(KeyCode::ArrowLeft),
        Key(KeyCode::ArrowLeft),
        Key(KeyCode::ArrowLeft),
        Click(Id::Start, 0.5),
        Release,
        Check("Start begins the run at once", |w| {
            let g = game(w);
            page(w).is_none() && g.world.is_cut_up() && !g.bot && g.world.phase == Phase::Playing
        }),
        Wait(1.5),
        Shot("cut-up"),
        Do(|w| crash(w, 1234)),
        Wait(1.0),
        Check("a crash ends it, and the best is saved at once", |w| {
            game(w).world.phase == Phase::Done && settings(w).cut_up_best >= 1234
        }),
        Wait(0.2),
        ENTER,
        Check("and one press later the next one is on", |w| {
            let g = game(w);
            g.world.phase == Phase::Playing && g.world.points() < 100 && g.world.car.speed > 20.0 && g.wreck.is_none()
        }),
        Do(|w| crash(w, 50)),
        Wait(1.5),
        Check("a worse one leaves the best alone", |w| settings(w).cut_up_best >= 1234),
        Check("the end of a run has buttons, and Go again comes first", |w| page(w) == Some(Page::Finish) && focus(w) == Some(Id::Restart) && !w.resource::<Menu>().open),
        Shot("cut-up-end"),
        Key(KeyCode::ArrowDown),
        Check("below it is the leaderboard", |w| focus(w) == Some(Id::ThisBoard)),
        Pad(pad::RIGHT),
        Check("beside that the clip", |w| focus(w) == Some(Id::SaveClip)),
        Pad(pad::RIGHT),
        Check("and then the menu", |w| focus(w) == Some(Id::QuitToMenu)),
        Do(|w| w.resource_mut::<Controls>().device = Device::Gamepad),
        Wait(0.2),
        Shot("cut-up-end-gamepad"),
        // The dial of a wheel.
        Pad(22),
        Pad(22),
        Pad(22),
        Pad(23),
        Check("and Go again with a wheel", |w| page(w).is_none() && game(w).world.phase == Phase::Playing && game(w).wreck.is_none()),
        Do(|w| crash(w, 50)),
        Wait(1.5),
        Click(Id::Restart, 0.2),
        Release,
        Check("a click does it as well", |w| page(w).is_none() && game(w).world.phase == Phase::Playing),
        Do(|w| crash(w, 50)),
        Wait(0.35),
        Key(KeyCode::KeyR),
        Check("R goes again right after a crash", |w| game(w).world.phase == Phase::Playing && game(w).wreck.is_none()),
        Do(|w| crash(w, 50)),
        Wait(1.5),
        Key(KeyCode::Escape),
        Key(KeyCode::ArrowUp),
        ENTER,
        Click(Id::Solo, 0.5),
        Release,
        Wait(0.5),
        Shot("cut-up-best"),
        Click(Id::Events, 0.5),
        Release,
        Wait(0.5),
        Shot("cut-up-events"),
        Key(KeyCode::Escape),
        Key(KeyCode::Escape),
        Check("back from the highway", |w| page(w) == Some(Page::Main) && game(w).bot),
        Wait(0.5),
        // With friends.
        Do(|w| {
            let setup = settings(w).solo;
            w.write_message(Request::Alone(setup, protocol::Bots { count: 3, skill: protocol::Skill::Normal }));
        }),
        Wait(0.5),
        Do(|w| {
            let world = &mut w.resource_mut::<Game>().world;
            world.guide(&[1, 2]);
            world.skip_intro();
            world.tick = sim::GO_TICK;
            world.phase = Phase::Playing;
            let mut session = w.resource_mut::<Session>();
            session.time_left = Some(61.0);
            session.runners = [(1, 8_410, true), (2, 5_120, false)].map(|(id, points, going)| Runner { id, s: 300.0, points, going }).into();
        }),
        Wait(1.0),
        Do(|w| w.resource_mut::<Session>().time_left = Some(59.0)),
        Wait(0.6),
        Check("the last minute is called out", |w| game(w).callouts.says("1 MINUTE LEFT")),
        Shot("cut-up-match-minute"),
        Do(|w| w.resource_mut::<Session>().time_left = Some(28.0)),
        Wait(1.0),
        Shot("cut-up-match-soon"),
        Do(|w| w.resource_mut::<Session>().time_left = Some(9.0)),
        Wait(0.6),
        Shot("cut-up-match-hurry"),
        Do(|w| crash(w, 4_200)),
        Wait(1.7),
        Check("a run in a match ends with buttons too", |w| page(w) == Some(Page::Finish) && focus(w) == Some(Id::Restart)),
        Shot("cut-up-match-end"),
        Key(KeyCode::ArrowDown),
        Check("one can watch the others", |w| focus(w) == Some(Id::WatchOthers)),
        Key(KeyCode::Enter),
        Check("with one press", |w| page(w).is_none() && game(w).spectates == Some(1)),
        Key(KeyCode::KeyR),
        Check("and go again from there", |w| game(w).wreck.is_none() && game(w).spectates.is_none() && game(w).world.phase == Phase::Playing),
        Do(|w| crash(w, 300)),
        Wait(1.7),
        Key(KeyCode::Enter),
        Check("Enter goes again, and does not open the chat", |w| game(w).wreck.is_none() && !w.resource::<Chat>().open),
        Do(|w| crash(w, 300)),
        Do(|w| w.resource_mut::<Session>().time_left = Some(0.0)),
        Wait(1.7),
        Check("no button for another run once the time is up", |w| page(w) == Some(Page::Finish) && focus(w).is_none()),
        Shot("cut-up-match-over"),
        Do(|w| {
            w.write_message(Request::Leave);
        }),
        Wait(0.5),
        Do(|w| w.resource_mut::<NextState<Screen>>().set(Screen::MainMenu)),
        Wait(0.5),
        Check("and out of the match again", |w| page(w) == Some(Page::Main)),
    ]
}

/// From the main menu and back.
fn getaway() -> Vec<Step> {
    const ENTER: Step = Key(KeyCode::Enter);
    vec![
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            s.solo = crate::MatchSetup { mode: Mode::Golf, road: sim::Road::CoastBends, ..default() };
            s.rivals = protocol::Bots { count: 3, skill: protocol::Skill::Normal };
        }),
        Click(Id::Solo, 0.5),
        Release,
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Mode)),
        Key(KeyCode::ArrowLeft),
        Key(KeyCode::ArrowLeft),
        Key(KeyCode::ArrowLeft),
        Check("Getaway is one of the modes, on the same road", |w| {
            let s = settings(w).solo;
            s.is_getaway() && s.road == sim::Road::CoastBends
        }),
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Bots)),
        Key(KeyCode::ArrowRight),
        Check("how many there are and how good is kept", |w| settings(w).rivals == protocol::Bots { count: 1, skill: protocol::Skill::Hard }),
        Key(KeyCode::ArrowLeft),
        Do(|w| {
            w.resource_mut::<Settings>().solo.road = sim::Road::CutUp;
            w.resource_mut::<Menu>().focus = Some(Id::Road);
        }),
        Wait(0.2),
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Begins)),
        Key(KeyCode::ArrowRight),
        Wait(4.0),
        Check("on the highway it has a scenery of its own", |w| settings(w).solo.begins == 1 && settings(w).solo.is_getaway() && game(w).begins == 1),
        Shot("getaway-setup"),
        Click(Id::Start, 0.5),
        Release,
        Wait(2.5),
        Check("Start begins the first round, with us as the robber", |w| page(w).is_none() && game(w).world.is_robber()),
        Shot("getaway"),
        Do(|w| hurries(w, 28)),
        Wait(0.5),
        Shot("getaway-soon"),
        Do(|w| hurries(w, 9)),
        Wait(0.5),
        Check("the last seconds are the same clock as everywhere", |w| {
            crate::hurry::left(game(w), w.resource::<Session>()).is_some_and(|left| (6.0..10.0).contains(&left))
        }),
        Shot("getaway-hurry"),
        Do(|w| rounds_off(w, Some(sim::chase::Ending::Busted))),
        Wait(0.2),
        Shot("getaway-over"),
        Do(|w| rounds_off(w, None)),
        Key(KeyCode::Escape),
        Wait(0.5),
        Check("there is a pause at home, without starting again", |w| page(w) == Some(Page::Pause) && game(w).paused),
        Shot("getaway-pause"),
        Key(KeyCode::Escape),
        Wait(14.0),
        Check("the results come after the last round", |w| page(w) == Some(Page::Results)),
        Wait(1.5),
        Shot("getaway-results"),
        ENTER,
        Wait(0.5),
        Check("and one press later it goes again", |w| page(w).is_none() && game(w).world.is_robber()),
        Key(KeyCode::Escape),
        Key(KeyCode::ArrowUp),
        ENTER,
        Check("back from the heist", |w| page(w) == Some(Page::Main) && game(w).bot && !w.resource::<Session>().alone),
        Do(|w| w.resource_mut::<Settings>().solo = default()),
        Wait(0.5),
    ]
}

/// Alone, all four rounds of it, and in a lobby up to the first.
fn downhill() -> Vec<Step> {
    const ESC: Step = Key(KeyCode::Escape);
    let round = |shot: &'static str| {
        [Do(fake::go_on), Wait(1.2), Do(|w| w.resource_mut::<Game>().world.skip_intro()), Wait(1.5), Shot(shot), Do(over_and_out), Wait(1.0)]
    };
    let mut steps = vec![
        // First a visit to the mall, where one can have another car, and look around in the shop without leaving.
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            s.solo = crate::MatchSetup { mode: Mode::Race, road: sim::Road::CarMeet, ..default() };
        }),
        Click(Id::Solo, 0.5),
        Release,
        Click(Id::Start, 0.5),
        Release,
        // It begins once its place is made.
        Wait(4.0),
        Do(|w| w.resource_mut::<Game>().world.skip_intro()),
        Wait(5.0),
        Check("everybody is at the meet in their own car", |w| page(w).is_none() && game(w).world.is_meet() && game(w).world.car.kind == settings(w).car),
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            s.car = s.next_car(1).unwrap();
        }),
        Wait(0.5),
        Check("another car takes its place", |w| game(w).world.car.kind == settings(w).car && game(w).world.own_kind() == settings(w).car && settings(w).car != CarKind::Coupe),
        ESC,
        Wait(0.5),
        Shot("meet-pause"),
        Click(Id::Shop, 0.5),
        Release,
        Check("the shop opens at the meet", |w| page(w) == Some(Page::Shop) && *w.resource::<State<Screen>>().get() == Screen::Playing && game(w).world.is_meet()),
        Wait(2.0),
        Shot("meet-shop"),
        ESC,
        Check("and leads back to it", |w| page(w) == Some(Page::Pause) && focus(w) == Some(Id::Shop) && game(w).world.is_meet()),
        Click(Id::QuitToMenu, 0.5),
        Release,
        Wait(0.5),
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            s.car = CarKind::Coupe;
            s.solo = crate::MatchSetup { mode: Mode::Golf, road: sim::Road::CoastBends, ..default() };
            s.rivals = protocol::Bots { count: 3, skill: protocol::Skill::Normal };
            s.server = "golf.example.com".into();
        }),
        Click(Id::Solo, 0.5),
        Release,
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Mode)),
        Key(KeyCode::ArrowLeft),
        Check("the Car Meet is the last mode", |w| settings(w).solo.is_meet() && settings(w).solo.mode == Mode::Race),
        // As after closing the game here: nothing is known from before.
        Do(|w| w.resource_mut::<Menu>().usual = None),
        Key(KeyCode::ArrowRight),
        Check("its empty road doesn't stay for other modes", |w| !settings(w).solo.is_meet() && settings(w).solo.density == 1 && settings(w).solo.harm == sim::Harm::Normal),
        Do(|w| w.resource_mut::<Settings>().solo.road = sim::Road::CoastBends),
        Key(KeyCode::ArrowLeft),
        Wait(3.0),
        Shot("meet-setup"),
        Check("and the car behind the menu stays parked", |w| game(w).world.car.speed.abs() < 0.5),
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Road)),
        Key(KeyCode::ArrowRight),
        Check("the meet has a casino", |w| settings(w).solo.is_meet() && settings(w).solo.road == sim::Road::Casino),
        Wait(3.0),
        Shot("casino-setup"),
        Check("and the car behind the menu stays parked", |w| game(w).world.car.speed.abs() < 0.5),
        Key(KeyCode::ArrowLeft),
        Check("and the mall", |w| settings(w).solo.road == sim::Road::CarMeet),
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Mode)),
        Key(KeyCode::ArrowLeft),
        Check("Downhill is a mode with a road of its own", |w| settings(w).solo.is_downhill() && settings(w).solo.mode == Mode::Race),
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Rolls)),
        Key(KeyCode::ArrowRight),
        Check("a ball can come along", |w| settings(w).solo.is_downhill() && settings(w).solo.mode == Mode::Golf),
        Wait(3.0),
        Shot("downhill-setup"),
        Key(KeyCode::ArrowRight),
        Click(Id::Start, 0.5),
        Release,
        Wait(1.0),
        Check("the first round is on at once, without a twist", |w| page(w).is_none() && game(w).world.is_downhill()),
        Do(|w| w.resource_mut::<Game>().world.skip_intro()),
        Wait(1.5),
        Shot("downhill-plain"),
        Do(over_and_out),
        Wait(1.0),
    ];
    steps.extend([
        Check("points after a round", |w| page(w) == Some(Page::Between) && matches!(stage(w), Some(protocol::Stage::Standings { .. })) && focus(w) == Some(Id::Ready)),
        Shot("downhill-standings"),
        Wait(0.6),
        Key(KeyCode::Enter),
        Check("then the next one is drawn", |w| page(w) == Some(Page::Between) && matches!(stage(w), Some(protocol::Stage::Reveal { .. }))),
        Shot("downhill-draw"),
        Key(KeyCode::Enter),
        Check("one press doesn't end it", |w| page(w) == Some(Page::Between)),
    ]);
    steps.extend(round("downhill-fore"));
    steps.extend([Wait(0.6), Key(KeyCode::Enter), Wait(0.3)]);
    steps.extend(round("downhill-fog"));
    steps.extend([Wait(0.6), Key(KeyCode::Enter), Wait(0.3), Shot("downhill-draw-last")]);
    steps.extend(round("downhill-oncoming"));
    steps.extend([
        Wait(2.0),
        Check("the last round ends with a podium", |w| page(w) == Some(Page::Results) && stage(w) == Some(protocol::Stage::Over)),
        Shot("downhill-podium"),
        ESC,
        Check("back from the hill", |w| page(w) == Some(Page::Setup) && !w.resource::<Session>().alone),
        ESC,
        Do(|w| w.resource_mut::<Settings>().solo = default()),
        Click(Id::Multiplayer, 0.5),
        Release,
        Click(Id::NewLobby, 0.5),
        Release,
        Click(Id::Create, 0.5),
        Release,
        Wait(1.2),
        Click(Id::Events, 0.5),
        Release,
        Click(Id::Event(protocol::Event { mode: protocol::Mode::Race, road: sim::Road::Downhill.index() }), 0.5),
        Release,
        Check("a lobby can go down the hill", |w| page(w) == Some(Page::Room) && w.resource::<Session>().room.as_ref().is_some_and(|r| r.setup.is_downhill() && r.setup.contact)),
        Shot("downhill-room"),
        Click(Id::OpenRules, 0.5),
        Release,
        Shot("downhill-rules"),
        ESC,
        Click(Id::Events, 0.5),
        Release,
        Shot("downhill-events"),
        Click(Id::Event(protocol::Event { mode: protocol::Mode::Golf, road: 0 }), 0.5),
        Release,
        Check("other events are as they were", |w| w.resource::<Session>().room.as_ref().is_some_and(|r| r.setup.road == sim::Road::LongDrive && !r.setup.contact && r.setup.density == 1)),
        ESC,
        ESC,
        ESC,
        ESC,
        Check("home from the hill", |w| page(w) == Some(Page::Main)),
        Wait(0.5),
        Do(|w| {
            let mut settings = w.resource_mut::<Settings>();
            settings.solo.road = sim::Road::Downhill;
            settings.solo.mode = Mode::Race;
            settings.rivals = protocol::Bots { count: 1, skill: protocol::Skill::ALL[0] };
        }),
        Click(Id::Solo, 0.5),
        Release,
        Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Bots)),
        Key(KeyCode::ArrowLeft),
        Check("nobody else is before the first bot, and then it is a run for the leaderboards", |w| settings(w).against_clock()),
        Wait(0.3),
        Shot("downhill-clock"),
        Key(KeyCode::ArrowRight),
        Check("and one bot comes after it", |w| settings(w).rivals.count == 1),
        Key(KeyCode::ArrowLeft),
        Click(Id::Start, 0.5),
        Release,
        Wait(1.0),
        Check("it starts without a referee, and counts", |w| {
            page(w).is_none() && game(w).world.is_downhill() && game(w).week.is_some() && !w.resource::<Session>().alone
        }),
        ESC,
        Click(Id::QuitToMenu, 0.5),
        Release,
        Do(|w| w.resource_mut::<Settings>().solo = default()),
        Wait(0.5),
    ]);
    steps
}

/// Right behind somebody, much too fast.
fn crash(w: &mut World, points: u32) {
    let world = &mut w.resource_mut::<Game>().world;
    let Some(i) = (0..world.traffic.vehicles.len()).find(|&i| world.traffic.position(i, world.time) > world.car.s + 30.0) else { return };
    world.style = points as f32;
    // Trucks are long: inside of one there is nothing to hit.
    let gap = world.traffic.vehicles[i].kind.size().2 + 4.8;
    (world.car.s, world.car.speed) = (world.traffic.position(i, world.time) - gap, 70.0);
    world.car.x = world.traffic.vehicles[i].x;
}

/// From the main menu and back.
fn mini_golf() -> Vec<Step> {
    use KeyCode::{ArrowLeft, ArrowRight, ArrowUp, Enter, Escape};
    const UP: Step = Key(ArrowUp);
    const LEFT: Step = Key(ArrowLeft);
    const RIGHT: Step = Key(ArrowRight);
    const MODE: Step = Do(|w| w.resource_mut::<Menu>().focus = Some(Id::Mode));
    const ENTER: Step = Key(Enter);
    const ESC: Step = Key(Escape);
    vec![
        Do(|w| {
            let mut s = w.resource_mut::<Settings>();
            (s.solo, s.server) = (crate::MatchSetup::default(), "golf.example.com".into());
        }),
        // Alone.
        Click(Id::Solo, 0.5),
        Release,
        MODE,
        RIGHT,
        // It is laid out once somebody stays with it.
        Wait(3.5),
        Check("the mode after golf is mini golf, on its own course and without traffic", |w| {
            let (s, g) = (settings(w).solo, &game(w).world);
            s.road == sim::Road::PuttPalace && s.carts && g.mode == Mode::Golf && g.traffic.vehicles.len() == sim::PLAYERS
        }),
        Check("where everybody has a golf cart, and keeps the car of their choice", |w| {
            settings(w).car != CarKind::GolfCart && game(w).world.car.kind == CarKind::GolfCart
        }),
        Wait(2.0),
        Shot("putt-setup"),
        Click(Id::Carts, 0.95),
        Release,
        Check("unless they want any car", |w| !settings(w).solo.carts),
        Wait(1.0),
        Shot("putt-setup-any-car"),
        Click(Id::Carts, 0.95),
        Release,
        MODE,
        LEFT,
        Wait(3.5),
        Check("and golf has its own rules again", |w| {
            game(w).world.putt.is_none() && game(w).world.car.kind == settings(w).car
        }),
        MODE,
        RIGHT,
        Click(Id::Start, 0.5),
        Release,
        Check("nine holes begin", |w| page(w).is_none() && game(w).world.putt.is_some() && !game(w).bot),
        Wait(1.5),
        Shot("putt-intro"),
        ENTER,
        Wait(4.5),
        Shot("putt-hud"),
        Do(|w| w.resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyL)),
        Wait(0.4),
        Check("the card is up while its key is held", |w| w.resource::<crate::card::Up>().0),
        Shot("putt-card-held"),
        Do(|w| w.resource_mut::<ButtonInput<KeyCode>>().release_all()),
        Wait(0.3),
        Check("and gone again", |w| !w.resource::<crate::card::Up>().0),
        Do(|w| putts(w, &[2, 1, 4, 3])),
        Wait(1.5),
        Check("everybody sees the ball drop first", |w| !w.resource::<crate::card::Up>().0),
        Wait(1.5),
        Check("it comes by itself between two holes", |w| w.resource::<crate::card::Up>().0),
        Shot("putt-card-between"),
        Wait(2.8),
        Check("and then the next one begins", |w| {
            game(w).world.putt.is_some_and(|r| r.hole == 4 && !r.done) && !w.resource::<crate::card::Up>().0
        }),
        Do(|w| late(w, 9)),
        Wait(0.5),
        Shot("putt-hurry"),
        Do(|w| drop_in(w, &[2, 1, 4, 3, 5, 2, 3, 10, 2])),
        // The line is on its way in before.
        Wait(1.0),
        Shot("putt-last-ball"),
        Wait(3.0),
        Shot("putt-finale"),
        Do(|w| w.resource_mut::<Game>().finale.iter_mut().for_each(|f| f.age = f.length())),
        Wait(1.0),
        Check("the round is over, and the card tells all", |w| {
            game(w).world.phase == Phase::Done && w.resource::<crate::card::Up>().0
        }),
        Shot("putt-end"),
        Check("with buttons under it", |w| page(w) == Some(Page::Finish) && focus(w) == Some(Id::Restart)),
        RIGHT,
        RIGHT,
        RIGHT,
        Check("side by side", |w| focus(w) == Some(Id::QuitToMenu)),
        ESC,
        UP,
        ENTER,
        Check("back from the nine holes", |w| page(w) == Some(Page::Main) && game(w).bot),
        // The same with others.
        Click(Id::Multiplayer, 0.5),
        Release,
        Click(Id::NewLobby, 0.5),
        Release,
        Click(Id::Create, 0.5),
        Release,
        Wait(1.2),
        Click(Id::Events, 0.5),
        Release,
        Click(Id::Event(protocol::Event { mode: protocol::Mode::Golf, road: sim::Road::PuttPalace.index() }), 0.5),
        Release,
        Check("a lobby can play the nine holes", |w| {
            w.resource::<Session>().room.as_ref().is_some_and(|r| r.setup.is_putt() && r.setup.carts && r.setup.balls && r.setup.contact)
        }),
        Shot("putt-room"),
        Click(Id::OpenRules, 0.5),
        Release,
        Shot("putt-rules"),
        Click(Id::Balls, 0.95),
        Release,
        Check("and leave each other's balls alone", |w| {
            w.resource::<Session>().room.as_ref().is_some_and(|r| !r.setup.balls)
        }),
        Click(Id::Balls, 0.95),
        Release,
        Click(Id::RoundLine, 0.95),
        Release,
        Check("and play without the aiming line", |w| {
            w.resource::<Session>().room.as_ref().is_some_and(|r| !r.setup.aim_line)
        }),
        Shot("putt-rules-no-line"),
        Click(Id::RoundLine, 0.95),
        Release,
        ESC,
        Click(Id::StartMatch, 0.5),
        Release,
        Wait(0.5),
        Do(|w| {
            let mut g = w.resource_mut::<Game>();
            g.world.skip_intro();
            g.world.guide(&[1, 2]);
            let row = sim::putt::Row::new(g.seed, 3, true);
            g.world.line_up(row, 0, &[(1, 1), (2, 2)]);
        }),
        Wait(4.0),
        Shot("putt-online"),
        Do(|w| {
            putts(w, &[2, 1, 3]);
            if let Some(round) = &mut w.resource_mut::<Game>().world.putt {
                round.next = None;
            }
            let mut session = w.resource_mut::<Session>();
            for (i, p) in session.room.iter_mut().flat_map(|r| &mut r.players).enumerate() {
                p.card = default();
                [3, 2, 4].iter().take(if i == 1 { 2 } else { 3 }).for_each(|n| p.card.write(*n, true, 4000));
            }
        }),
        Wait(1.5),
        Shot("putt-waiting"),
        Key(KeyCode::KeyC),
        Check("whoever is done can say that they are ready", |w| {
            w.resource::<Session>().room.iter().flat_map(|r| &r.players).any(|p| p.id == 0 && p.card.eager)
        }),
        Shot("putt-ready"),
        Do(|w| {
            putts(w, &[2, 1, 3]);
            let mut session = w.resource_mut::<Session>();
            session.room.iter_mut().flat_map(|r| &mut r.players).filter(|p| p.card.holes < 3).for_each(|p| p.card.write(10, false, 9000));
        }),
        Wait(3.0),
        Shot("putt-card-online"),
        Do(|w| w.resource_mut::<Game>().world.phase = Phase::Done),
        Wait(1.5),
        Check("the results are the card", |w| page(w) == Some(Page::Results)),
        Wait(1.0),
        Shot("putt-results"),
        ESC,
        ESC,
        ESC,
        ESC,
        Check("and home again", |w| page(w) == Some(Page::Main)),
        Wait(0.5),
    ]
}

fn stage(w: &World) -> Option<protocol::Stage> {
    w.resource::<Session>().played().and_then(|r| r.night).map(|n| n.stage)
}

/// An evening in a lobby: picked with the mode, five events, a rule picked by everything there is to pick
/// with, and the podium.
fn party_night() -> Vec<Step> {
    use KeyCode::{ArrowRight, Enter};
    use protocol::Stage;
    const ESC: Step = Key(KeyCode::Escape);
    vec![
        Do(|w| w.resource_mut::<Settings>().server = "golf.example.com".into()),
        Click(Id::Multiplayer, 0.5),
        Release,
        Click(Id::NewLobby, 0.5),
        Release,
        Click(Id::Create, 0.5),
        Release,
        Wait(1.2),
        Click(Id::Events, 0.5),
        Release,
        Shot("party-events"),
        Click(Id::Event(protocol::Event::PARTY), 0.5),
        Release,
        Check("a lobby can have a party", |w| page(w) == Some(Page::Room) && w.resource::<Session>().room.as_ref().is_some_and(|r| r.setup.is_party())),
        Shot("party-room"),
        Click(Id::OpenRules, 0.5),
        Release,
        Shot("party-rules"),
        Click(Id::Mode, 0.95),
        Release,
        Check("the next mode after it is the meet", |w| w.resource::<Session>().room.as_ref().is_some_and(|r| r.setup.is_meet())),
        Click(Id::Mode, 0.5),
        Release,
        Click(Id::Mode, 0.5),
        Release,
        Click(Id::Mode, 0.5),
        Release,
        Click(Id::Mode, 0.5),
        Release,
        Click(Id::Mode, 0.5),
        Release,
        Click(Id::Mode, 0.5),
        Release,
        Click(Id::Mode, 0.5),
        Release,
        Check("and it is back after all the others", |w| w.resource::<Session>().room.as_ref().is_some_and(|r| r.setup.is_party())),
        ESC,
        Click(Id::StartMatch, 0.5),
        Release,
        Wait(1.0),
        Shot("party-intro"),
        Do(over_and_out),
        Wait(1.0),
        Check("points after an event", |w| page(w) == Some(Page::Between) && matches!(stage(w), Some(Stage::Standings { .. })) && focus(w) == Some(Id::Ready)),
        Shot("party-standings"),
        ESC,
        Check("leaving takes two presses", |w| focus(w) == Some(Id::Leave) && page(w) == Some(Page::Between)),
        Key(KeyCode::ArrowUp),
        Key(Enter),
        Check("whoever is last picks", |w| matches!(stage(w), Some(Stage::Picking { picker: 0, .. })) && focus(w) == Some(Id::Rule(0))),
        Key(Enter),
        Check("but not with a press that was meant for the page before", |w| matches!(stage(w), Some(Stage::Picking { .. }))),
        Wait(0.6),
        Key(ArrowRight),
        Check("a key goes from card to card", |w| focus(w) == Some(Id::Rule(1))),
        Pad(pad::RIGHT),
        Check("and so does a gamepad", |w| focus(w) == Some(Id::Rule(2))),
        // The dial of a wheel.
        Pad(22),
        Check("and a wheel", |w| focus(w) == Some(Id::Rule(1))),
        Shot("party-picking"),
        Pad(pad::A),
        Check("everybody sees what it is", |w| matches!(stage(w), Some(Stage::Reveal { by: 0, silly, .. }) if silly.rule == protocol::Rule::IceCream)),
        Shot("party-reveal"),
        Wait(5.0),
        Check("and it goes on by itself", |w| page(w).is_none() && game(w).world.putt.is_some() && game(w).silly.is_some()),
        Do(|w| w.resource_mut::<Game>().world.skip_intro()),
        Wait(1.0),
        Shot("party-get-ready"),
        Wait(3.0),
        Shot("party-putt"),
        Do(over_and_out),
        Wait(1.0),
        Key(Enter),
        Wait(0.8),
        Check("somebody else picks now, and nobody else can", |w| matches!(stage(w), Some(Stage::Picking { picker: 2, .. })) && focus(w) == Some(Id::Leave)),
        Shot("party-others-pick"),
        Wait(0.6),
        Key(Enter),
        Check("one press does not end the evening", |w| page(w) == Some(Page::Between)),
        // As if time had run out.
        Do(|w| {
            let mut session = w.resource_mut::<Session>();
            if let Some(night) = session.room.as_mut().and_then(|r| r.night.as_mut()) {
                let silly = protocol::Silly { rule: protocol::Rule::Mirror, leader: 1 };
                night.stage = Stage::Reveal { until: 0, silly, by: protocol::NOBODY };
            }
        }),
        Wait(0.5),
        Shot("party-reveal-leader"),
        Do(|w| {
            // What ice looks like on a road.
            let mut session = w.resource_mut::<Session>();
            if let Some(Stage::Reveal { silly, .. }) = session.room.as_mut().and_then(|r| r.night.as_mut()).map(|n| &mut n.stage) {
                silly.rule = protocol::Rule::Ice;
            }
        }),
        Do(fake::go_on),
        Wait(1.0),
        Do(|w| w.resource_mut::<Game>().world.skip_intro()),
        Wait(1.0),
        Check("the road is icy", |w| game(w).world.weather == sim::Weather::Ice),
        Shot("party-ice"),
        Do(|w| connections(w, &[(1, protocol::Signal::Poor { tens: 24 })])),
        Wait(0.5),
        Shot("party-weak"),
        Wait(6.5),
        Shot("party-weak-told"),
        Do(|w| connections(w, &[])),
        Do(over_and_out),
        Wait(1.0),
        Shot("party-standings-later"),
        Do(|w| {
            // On to the last event.
            let mut session = w.resource_mut::<Session>();
            if let Some(night) = session.room.as_mut().and_then(|r| r.night.as_mut()) {
                night.event = 4;
                night.stage = Stage::Reveal { until: 0, silly: protocol::Silly { rule: protocol::Rule::FullTank, leader: 1 }, by: 2 };
            }
        }),
        Wait(0.2),
        Do(|w| w.resource_mut::<Session>().room.iter_mut().flat_map(|r| &mut r.players).for_each(|p| p.points[3] = if p.id == 0 { 8 } else { 5 })),
        Shot("party-last-event"),
    ]
    .into_iter()
    .chain(party_end())
    .collect()
}

fn party_end() -> Vec<Step> {
    const ESC: Step = Key(KeyCode::Escape);
    vec![
        Do(fake::go_on),
        Wait(1.0),
        Do(|w| w.resource_mut::<Game>().world.skip_intro()),
        Wait(1.0),
        Shot("party-boost"),
        Do(over_and_out),
        Wait(2.5),
        Check("the evening ends with a podium", |w| page(w) == Some(Page::Results) && stage(w) == Some(protocol::Stage::Over)),
        // It ends level, and says why somebody wins all the same.
        Shot("party-podium"),
        Click(Id::Cheer(1), 0.5),
        Release,
        Wait(0.7),
        Check("one can wave from it", |w| w.resource::<crate::podium::Shows>().0.len() == 1),
        Shot("party-podium-wave"),
        Click(Id::Again, 0.5),
        Release,
        Check("and have another party", |w| page(w) == Some(Page::Room) && w.resource::<Session>().room.as_ref().is_some_and(|r| r.setup.is_party() && r.players[0].ready)),
        ESC,
        ESC,
        ESC,
        ESC,
        Check("home from the party", |w| page(w) == Some(Page::Main)),
        Wait(0.5),
    ]
}

/// The game's own camera is only closed after everything has been worked out, so that nothing notices.
fn close_eye(script: Res<Script>, mut eye: Single<&mut Camera, With<crate::scene::Eye>>, photos: Query<(), With<Screenshot>>) {
    if !script.drawn && photos.is_empty() {
        eye.is_active = false;
    }
}

fn open_eye(mut eye: Single<&mut Camera, With<crate::scene::Eye>>) {
    if !eye.is_active {
        eye.is_active = true;
    }
}

fn run(world: &mut World) {
    // Whoever is at the computer may be typing in another window, or in this one
    // by mistake. Only the script's own input counts.
    world.resource_mut::<Messages<KeyboardInput>>().clear();
    world.resource_mut::<Messages<MouseButtonInput>>().clear();
    // The clock only starts once the graphics card is ready, which takes longer on one day than on another.
    if world.resource::<crate::warm::Warming>().is_on() {
        return;
    }
    let mut script = world.resource_mut::<Script>();
    script.drawn = script.still.is_some();
    if let Some((name, left)) = world.resource::<Script>().still {
        std::thread::sleep(PAUSE);
        world.resource_mut::<Script>().still = Some((name, left.saturating_sub(1)));
        if left == 0 && !world.resource::<crate::warm::Warming>().lacks() {
            world.resource_mut::<Script>().still = None;
            // The grain of motion blur is another one in each frame.
            world.insert_resource(FrameCount(0));
            take(world, name);
        }
        return;
    }
    world.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1) / RATE));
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
    if world.get::<Window>(window).is_some_and(|w| w.focused) {
        println!("note: this window has the keyboard focus");
    }
    match step {
        Wait(seconds) => world.resource_mut::<Script>().wait = seconds,
        Pad(button) => {
            // As if it were held in the frame before this one.
            world.resource_mut::<Menu>().fake_button = Some(button);
        }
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
            world.resource_mut::<Script>().still = Some((name, SETTLES));
            world.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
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

fn take(world: &mut World, name: &str) {
    for text in spilled(world) {
        println!("FAIL  {name}: over the edge: {text:?}");
        world.resource_mut::<Script>().failures += 1;
    }
    let mut script = world.resource_mut::<Script>();
    script.wait = 0.4;
    let path = format!("{}/{name}.png", script.folder);
    let shot = world.resource::<crate::offscreen::Canvas>().shot();
    world.spawn(shot).observe(save_to_disk(path));
}

fn mouse(world: &mut World, state: ButtonState) {
    let Ok(window) = world.query_filtered::<Entity, With<PrimaryWindow>>().single(world) else { return };
    world.write_message(MouseButtonInput { button: MouseButton::Left, state, window });
}

/// Clicks before this letter of what is in the field, going by how wide all of them are.
fn click_letter(world: &mut World, id: Id, letter: usize) {
    let found = world.query::<(&Spot, &bevy::text::TextLayoutInfo, &ComputedNode, &UiGlobalTransform)>().iter(world).find_map(|(spot, laid, n, t)| {
        let glyph = laid.glyphs.get(letter).filter(|_| *spot == Spot::Letters(id, 0))?;
        Some(t.translation + Vec2::new(glyph.position.x - glyph.atlas_info.rect.width() / 2.0 - n.size.x / 2.0, 0.0))
    });
    world.resource_mut::<Menu>().fake_cursor = found;
    mouse(world, ButtonState::Pressed);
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
