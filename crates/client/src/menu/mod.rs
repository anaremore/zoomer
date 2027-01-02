//! Every menu: which one is up, what has focus, and what choosing does.
//!
//! `drive` turns the keyboard, mouse and wheel into the same few moves, and
//! `draw` rebuilds the page when its description (see `pages`) changes.

pub mod events;
pub mod fake;
mod drawn;
mod goods;
mod keys;
pub mod pages;
mod party;
pub use party::number as part_number;
pub mod reel;
mod shots;
mod tuning;
pub mod ui;
mod dial;

use bevy::{
    app::AppExit,
    ecs::system::SystemParam,
    input::{ButtonState, keyboard::KeyboardInput, mouse::MouseWheel},
    clipboard::Clipboard,
    prelude::*,
    text::TextLayoutInfo,
    ui::UiGlobalTransform,
    window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode},
};
use identity::{boards::Shown, friends::Code};
use protocol::{Bots, Class, Hear};
use sim::{CarKind, Help, Mode, Phase};
use wheel::limiter::MAX_FORCE;

use crate::{
    Effects, Game, SPACINGS,
    audio::{UiSound, VoiceEffects},
    binds::{Action, Labels, Names, OPTIONS_BUTTON, Press},
    boards::Boards,
    chat::Chat,
    daily::{Daily, day_of},
    emotes::Choice,
    friends::{Entry, Friends},
    highway,
    input::{Controls, Device, pad},
    net::{Request, Room, Session, Status},
    update::{Step, Updates},
    people::{Character, Dice, Slot, cast, stage::Portrait},
    plate::{self, Plate},
    results,
    shop::{self, Aisle, Outfit, Shelf},
    settings::{
        FOV_OFFSET, MIC_VOLUME, MOST_MUTED, MatchSetup, NAME_LENGTH, PLAYER_COLORS, SERVER_LENGTH, Screen, Settings, Units,
        LOOK_SPEED, WHEEL_RANGE,
    },
};
use crate::voice::{NO_MIC, Voice};
use goods::Filter;
use pages::View;
use crate::tread::Topic;
pub use ui::{INK, microphone, signal_bars, signal_ink};
use ui::{El, Fonts, Live, Spot};

/// Everything that can have focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    Solo,
    /// Leads to the drive of the day, begins it, and shows its board.
    Today,
    StartToday,
    TodayBoard,
    Multiplayer,
    OpenFriends,
    OpenBoards,
    /// The same round as on the leaderboard, for oneself.
    DriveThis,
    OpenDriver,
    Shop,
    OpenSettings,
    Quit,
    Back,
    Car,
    Mode,
    Density,
    Harm,
    Weather,
    Contact,
    /// Whether players hit each other's balls, and what everybody drives in mini golf.
    Balls,
    /// Whether golf shows where the ball would go, in this lobby.
    RoundLine,
    Carts,
    /// Whether a ball comes along down the hill.
    Rolls,
    /// The scenery that a run on the endless highway begins in.
    Begins,
    Road,
    /// Which way round, where there are two.
    Route,
    Pattern,
    /// On the leaderboards: rounds played alone, or matches.
    Kind,
    When,
    /// Everyone, or only friends.
    Crowd,
    /// Cars, motorcycles, or only the one that `Car` names.
    Class,
    /// A row of the board.
    Record(u8),
    /// How the player is shown there.
    Shown,
    Start,
    Name,
    Plate,
    /// Done saying who you are.
    Meet,
    Code,
    /// One in the list, by its code.
    Lobby([u8; 5]),
    /// Leads to the page with a name and a password for a new lobby.
    NewLobby,
    LobbyName,
    Password,
    /// Shows and hides what is in there.
    Eye,
    Create,
    Join,
    /// Join with the password.
    Unlock,
    /// Another server: its address, going there, and the way to that page.
    Host,
    Visit,
    Elsewhere,
    /// Zoomer's own server.
    Home,
    /// The same, for its leaderboards.
    HomeBoards,
    /// On the keyboard for those who hold a gamepad or a wheel.
    Key(char),
    Shift,
    Erase,
    Done,
    Color,
    Ready,
    StartMatch,
    /// Starts the ten seconds before a match, or stops them.
    Countdown,
    /// The match that is running without us, and out of it again.
    Watch,
    Unwatch,
    /// For the host: from the meet back to the lobby, with everybody.
    CloseMeet,
    Leave,
    /// Back into the lobby we were in last.
    Rejoin,
    /// From the results: the same match once more, another one, or just back to the lobby.
    Again,
    Else,
    ToLobby,
    /// One of the rules on offer during Party Night, and an emote for everybody at its end.
    Rule(u8),
    Cheer(u8),
    /// Leads to the page with the events, one of them there, and one of the last setups.
    Events,
    Event(protocol::Event),
    Recent(u8),
    /// Leads to the page with everything about the next match.
    OpenRules,
    /// Something to say to everyone in the room.
    Say,
    Tab(Tab),
    /// A tab of the shop, which things it shows, and one of them by its place in `shop::ITEMS`.
    Aisle(Aisle),
    Filter(Filter),
    Goods(usize),
    /// What there is to mix a color with, see `dial`, and a ready-made one by its place in the palette.
    Rim,
    Strength,
    Bright,
    HexCode,
    PaintIt,
    Chip(u8),
    /// Which color of a thing with two.
    Which,
    /// One of `shop::BIKES`.
    Bike(CarKind),
    /// A round with it on, for free.
    TryOut,
    Knob(Knob),
    Fullscreen,
    Vsync,
    Fps,
    AimLine,
    Lighter,
    RiderStick,
    Quick,
    Motion,
    Units,
    SwapPedals,
    BigBass,
    /// Whose buttons are on the page.
    BindDevice,
    /// The first or second button for something.
    Bind(Action, u8),
    ResetBind(Action),
    ResetBinds,
    View,
    Manual,
    Handling,
    Server,
    /// A ready-made driver, or the player's own.
    Preset,
    Part(Slot),
    /// What is printed on it.
    Style(Slot),
    /// One of the colors of a part.
    Tint(Slot, usize),
    Randomize,
    AsBefore,
    /// Leads to the page with the wheel of emotes, and one of the places on it.
    OpenEmotes,
    Emote(usize),
    /// Leads to the page about how the car stands, and what there is on it.
    OpenTuning,
    Tires,
    Height,
    Camber,
    Stock,
    DriversTalk,
    Commentator,
    Cards,
    VoiceChat,
    OpenMic,
    VoiceEffects,
    Microphone,
    Speakers,
    /// Who hears whom during a match.
    Hear,
    Bots,
    /// Another player in the room by their number: how loud they are, and more about them.
    Person(u8),
    /// On the page about them.
    Mute,
    MakeHost,
    /// Out of the lobby.
    LetGo,
    /// The page to tell whoever runs the server about them, and what for.
    Report,
    ReportFor(protocol::Why),
    /// Somebody on the pages about friends, by their code.
    Pal([u8; 16]),
    CopyCode,
    CopyLobby,
    AddFriend,
    OpenBlocked,
    FriendCode,
    Paste,
    PasteInvite,
    /// Sends the question to whoever has the code that was typed.
    AskCode,
    /// The same to the person on the page.
    Ask,
    TakeInvitation,
    /// Goes to the lobby of a friend.
    Follow,
    Invite,
    SayYes,
    SayNo,
    TakeBack,
    Remove,
    Block,
    Unblock,
    /// Friends don't see that the player is here.
    Hidden,
    /// Small notices about friends.
    Notices,
    Resume,
    Restart,
    SaveClip,
    QuitToMenu,
    /// Those who are still going in a match of Cut Up.
    WatchOthers,
    /// At the end of a round: the course after this one, and the leaderboard that it was for.
    NextCourse,
    ThisBoard,
    /// Leads to the page about a newer version of the game.
    OpenUpdate,
    /// Gets it, or starts it if it is here.
    TakeUpdate,
    NotNow,
    StopUpdate,
    /// The page with the downloads, in the browser.
    OpenPage,
    /// Whether to look for newer versions.
    Updates,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Audio,
    Voice,
    Video,
    Controls,
    Buttons,
    Player,
}

impl Tab {
    const ALL: [Tab; 6] =
        [Tab::Audio, Tab::Voice, Tab::Video, Tab::Controls, Tab::Buttons, Tab::Player];

    fn name(self) -> &'static str {
        match self {
            Tab::Audio => "Audio",
            Tab::Voice => "Voice",
            Tab::Video => "Video",
            Tab::Controls => "Controls",
            Tab::Buttons => "Buttons",
            Tab::Player => "Player",
        }
    }
}

/// Settings with a slider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knob {
    Master,
    Music,
    Engine,
    Effects,
    Voices,
    Microphone,
    Gate,
    Fov,
    WheelStrength,
    WheelCentering,
    WheelRange,
    Vibration,
    LookSpeed,
}

impl Knob {
    fn field(self, s: &mut Settings) -> &mut f32 {
        match self {
            Knob::Master => &mut s.master,
            Knob::Music => &mut s.music,
            Knob::Engine => &mut s.engine,
            Knob::Effects => &mut s.sfx,
            Knob::Voices => &mut s.voice_volume,
            Knob::Microphone => &mut s.mic_volume,
            Knob::Gate => &mut s.noise_gate,
            Knob::Fov => &mut s.fov_offset,
            Knob::WheelStrength => &mut s.wheel_strength,
            Knob::WheelCentering => &mut s.wheel_centering,
            Knob::WheelRange => &mut s.wheel_range,
            Knob::Vibration => &mut s.vibration,
            Knob::LookSpeed => &mut s.look_speed,
        }
    }

    fn get(self, s: &Settings) -> f32 {
        match self {
            Knob::Master => s.master,
            Knob::Music => s.music,
            Knob::Engine => s.engine,
            Knob::Effects => s.sfx,
            Knob::Voices => s.voice_volume,
            Knob::Microphone => s.mic_volume,
            Knob::Gate => s.noise_gate,
            Knob::Fov => s.fov_offset,
            Knob::WheelStrength => s.wheel_strength,
            Knob::WheelCentering => s.wheel_centering,
            Knob::WheelRange => s.wheel_range,
            Knob::Vibration => s.vibration,
            Knob::LookSpeed => s.look_speed,
        }
    }

    /// Lowest, highest, one key press, and the finest step for the mouse.
    fn range(self) -> (f32, f32, f32, f32) {
        match self {
            Knob::Fov => (FOV_OFFSET.0, FOV_OFFSET.1, 1.0, 1.0),
            Knob::Microphone => (0.0, MIC_VOLUME, 0.1, 0.05),
            Knob::WheelStrength => (0.0, MAX_FORCE, 0.01, 0.01),
            Knob::WheelRange => (WHEEL_RANGE.0, WHEEL_RANGE.1, 5.0, 5.0),
            Knob::LookSpeed => (LOOK_SPEED.0, LOOK_SPEED.1, 0.05, 0.05),
            _ => (0.0, 1.0, 0.05, 0.01),
        }
    }

    fn share(self, s: &Settings) -> f32 {
        let (low, high, ..) = self.range();
        (self.get(s) - low) / (high - low)
    }

    fn show(self, value: f32) -> String {
        match self {
            Knob::Fov if value.abs() < 0.5 => "Normal".into(),
            Knob::Fov => format!("{value:+.0}°"),
            Knob::WheelRange => format!("{value:.0}°"),
            Knob::Vibration | Knob::WheelCentering if value == 0.0 => "Off".into(),
            _ => format!("{:.0}%", value * 100.0),
        }
    }

    /// Rounds to a tidy step and stays in range.
    fn put(self, s: &mut Settings, value: f32) -> bool {
        let (low, high, _, snap) = self.range();
        let value = (value / snap).round() * snap;
        // Rounding must not leave the ends just out of reach.
        let value = if value > high - snap / 2.0 { high } else { value.max(low) };
        let changed = (value - self.get(s)).abs() > 1e-4;
        if changed {
            *self.field(s) = value;
        }
        changed
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Main,
    Setup,
    /// The drive of the day.
    Today,
    Driver,
    Emotes,
    Shop,
    /// The leaderboards.
    Records,
    /// The first time the game opens: who is driving?
    Hello,
    /// Multiplayer, but not in a room.
    Door,
    NewLobby,
    /// Asks for the password of a lobby.
    Locked,
    /// Which server to play on.
    Host,
    /// Before the very first server.
    Welcome,
    Connecting,
    /// A keyboard on the screen, in front of any other page.
    Board,
    Room,
    /// Party Night, between two events.
    Between,
    Results,
    Settings,
    Pause,
    /// The end of a round played alone. The game goes on behind it, and nothing counts as open.
    Finish,
    Friends,
    /// One friend, or somebody who may become one.
    Person,
    AddFriend,
    Blocked,
    /// What to report somebody for.
    Report,
    /// A newer version of the game.
    Update,
    /// What to play, as pictures.
    Events,
    /// Everything about the next match in the lobby.
    Rules,
    /// How the car stands.
    Tuning,
}

/// Moving pictures on a page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shows {
    pub film: bool,
    pub car: bool,
}

impl Page {
    fn first_focus(self, menu: &Menu, items: &[Id]) -> Id {
        match self {
            Page::Main => menu.came_from,
            Page::Setup => Id::Start,
            Page::Today => Id::StartToday,
            Page::Records if items.contains(&Id::HomeBoards) => Id::HomeBoards,
            // That of mini golf and Cut Up has nothing to choose there.
            Page::Records => menu.record.unwrap_or(if items.contains(&Id::Kind) { Id::Kind } else { Id::Crowd }),
            Page::Driver => Id::Preset,
            Page::Emotes => Id::Emote(0),
            Page::Tuning => [Id::Tires, Id::Car].into_iter().find(|i| items.contains(i)).unwrap_or(Id::Back),
            Page::Shop => Id::Aisle(menu.aisle),
            Page::Hello => Id::Name,
            Page::Door if items.contains(&Id::Rejoin) => Id::Rejoin,
            Page::Door => menu.came_in,
            Page::Host => Id::Host,
            Page::Welcome => Id::Home,
            Page::NewLobby => Id::Create,
            Page::Locked => Id::Password,
            Page::Board => Id::Key('g'),
            Page::Connecting => Id::Leave,
            Page::Between => items.iter().copied().find(|i| matches!(i, Id::Ready | Id::Rule(_))).unwrap_or(Id::Leave),
            Page::Results => [Id::Again, Id::Ready].into_iter().find(|i| items.contains(i)).unwrap_or(Id::ToLobby),
            Page::Room if items.contains(&Id::Watch) => Id::Watch,
            Page::Room if items.contains(&Id::StartMatch) => Id::StartMatch,
            Page::Room if !items.contains(&Id::Ready) => Id::Events,
            Page::Room => Id::Ready,
            Page::Settings => Id::Tab(menu.tab),
            Page::Pause => Id::Resume,
            Page::Finish => items.first().copied().unwrap_or(Id::Restart),
            // Whoever waits for an answer is at the top.
            Page::Friends => items.iter().copied().find(|i| matches!(i, Id::Pal(_))).unwrap_or(Id::AddFriend),
            Page::AddFriend => Id::FriendCode,
            Page::Update => items.first().copied().unwrap_or(Id::Back),
            Page::Blocked | Page::Rules => items.first().copied().unwrap_or(Id::Back),
            Page::Events => items.iter().copied().find(|i| matches!(i, Id::Event(_))).unwrap_or(Id::Back),
            // Nothing is sent by pressing once too often.
            Page::Report => Id::Back,
            // Nothing that takes something away.
            Page::Person => match items.first() {
                Some(Id::Remove | Id::TakeBack | Id::Block | Id::MakeHost | Id::Report) | None => Id::Back,
                Some(first) => *first,
            },
        }
    }
}

/// What the page about one person is about.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Someone {
    /// Missing if they haven't proven who they are.
    code: Option<Code>,
    /// Their number in the room, if the player picked them there.
    seat: Option<u8>,
    name: String,
}

/// Pages in front of any other page: about friends, the next match and some others.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Layer {
    Friends,
    Person(Someone),
    Add,
    Blocked,
    Report(Someone),
    Update,
    Emotes,
    Events,
    Rules,
    Tuning,
}

/// Where in the multiplayer pages, outside a room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Door {
    #[default]
    List,
    New,
    Locked,
    /// Choosing a server.
    Host,
    /// The same for the first time.
    Welcome,
}

/// Lobbies that fit on the page at once.
const LIST_ROWS: usize = 7;
/// And rows of a leaderboard.
const BOARD_ROWS: usize = 10;
/// And friends.
const FRIEND_ROWS: usize = 8;

/// What scrolls on this page, and how much of it fits.
fn list(page: Option<Page>, menu: &Menu, session: &Session, boards: &Boards, friends: &Friends) -> (Vec<Option<Id>>, usize) {
    let people = |all: Vec<Entry>| (all.iter().map(|e| Some(Id::Pal(e.code.0))).collect(), FRIEND_ROWS);
    match page {
        Some(Page::Shop) => (menu.stock.iter().map(|l| l.id()).collect(), goods::ROWS),
        Some(Page::Friends) => people(friends.entries(session)),
        Some(Page::Blocked) => people(friends.blocked()),
        Some(Page::Records) => ((0..boards.rows().len()).map(|i| Some(Id::Record(i as u8))).collect(), BOARD_ROWS),
        _ => (session.listing.lobbies.iter().map(lobby_id).collect(), LIST_ROWS),
    }
}

fn lobby_id(lobby: &protocol::Lobby) -> Option<Id> {
    lobby.code.as_bytes().try_into().ok().map(Id::Lobby)
}

/// The keyboard on the screen is up.
#[derive(Clone, Copy, Debug)]
struct Board {
    /// What is being typed, and where to go from there.
    field: Id,
    next: Id,
    capitals: bool,
}

/// A menu on top of a round in progress. The screen stays `Playing`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Overlay {
    Pause,
    Settings,
    /// At a car meet, which goes on around it.
    Shop,
}

#[derive(Resource)]
pub struct Menu {
    /// Any menu is up, so nobody is driving.
    pub open: bool,
    /// Unattended run: ignore the real mouse and window focus.
    pub automated: bool,
    /// Somebody chose to. `clips` takes it from here.
    pub saves_clip: bool,
    /// The drive of today, always the current one: see `drive`.
    today: Daily,
    /// Whether the main menu leads to it.
    dailies: bool,
    /// In place of the page for a round of one's own.
    on_today: bool,
    /// Start was pressed there, and the traffic of the week may still come.
    eager: bool,
    /// A meet alone that begins as soon as its place is made.
    arriving: Option<MatchSetup>,
    /// What everybody gets to drive in what is set up here, if it isn't what they chose.
    pub dealt: Option<CarKind>,
    /// What was chosen before mini golf or Cut Up, where much of it has no meaning.
    usual: Option<MatchSetup>,
    overlay: Option<Overlay>,
    /// The end of a round played alone is on the screen, or that of a run of Cut Up.
    finish: bool,
    /// And its buttons take what is pressed, such as Enter.
    pub chooses: bool,
    /// Pages about friends, the last one in front, and what had focus before each.
    layers: Vec<(Layer, Option<Id>)>,
    /// Seconds for which nothing is taken in, as the page came up by itself.
    deaf: f32,
    /// How far Party Night was, to notice when it goes on.
    night: Option<(u8, std::mem::Discriminant<protocol::Stage>)>,
    /// Seconds since anything was pressed.
    still: f32,
    /// Chosen once there. The second time does it.
    sure: Option<Id>,
    /// Friend code being typed.
    friend_code: String,
    /// Stands in for the clipboard in automated runs, which must not touch the real one.
    pocket: String,
    /// Whether copying the lobby invite worked, and for how many seconds to say so.
    copied_lobby: Option<(bool, f32)>,
    /// Nobody has said who they are yet.
    pub stranger: bool,
    focus: Option<Id>,
    /// What was last chosen on the main menu, to return to.
    came_from: Id,
    /// Where to return to outside a room: creating or joining.
    came_in: Id,
    tab: Tab,
    /// Whose buttons can be changed, and the one that is waiting for a new one.
    device: Device,
    ask: Option<keys::Ask>,
    /// It took what was pressed in this frame, which means nothing else.
    asked: bool,
    /// What came of it.
    news: String,
    /// The open tab of the shop, and what is on it.
    aisle: Aisle,
    filter: Filter,
    stock: Vec<goods::Line>,
    /// The group that is looked at.
    shelf: Shelf,
    /// The last thing in the shop that had the focus.
    looked: Option<usize>,
    /// The bike that the shop shows, on the tab for them.
    ride: Option<CarKind>,
    /// A color on the wheel, in the shop or on the page of the driver.
    mixing: Option<dial::Mixing>,
    /// Chosen once in the shop. The second time buys it.
    asking: Option<usize>,
    /// Seconds for which the horn that is looked at still sounds.
    ringing: f32,
    /// The last look the player put together, to come back to after a ready-made one.
    outfit: Option<Character>,
    /// The picture still shows another course than the one that was chosen.
    pub laying_out: bool,
    /// How the driver looked before the first surprise.
    before: Option<Character>,
    /// A car that is looked at but can't be picked yet.
    locked: Option<CarKind>,
    door: Door,
    /// The first lobby of the list that is in view, or the first row of the board.
    scroll: usize,
    /// The row of the board that was watched, to come back to.
    record: Option<Id>,
    /// For how long the same thing has had focus.
    rested: (Option<Id>, f32),
    /// Code of the lobby whose password is being typed.
    wanted: String,
    /// Name and password being typed.
    lobby_name: String,
    password: String,
    /// The password can be read on the page.
    reveal: bool,
    /// Address of a server being typed.
    host: String,
    board: Option<Board>,
    /// The field with the caret, and how many letters are behind it. See `after`.
    caret: (Option<Id>, usize),
    /// Room code being typed.
    code: String,
    /// License plate as it is being typed, spaces at the end and all.
    plate: String,
    /// Held with the mouse.
    pressed: Option<Id>,
    /// Items on the page in reading order, for up and down.
    order: Vec<Id>,
    /// The page whose items are on screen now.
    drawn: Option<Page>,
    /// The page has the film of the course, or the car on its turntable. They cost as much as
    /// another view of the road, so nobody films what nobody sees.
    pub shows: Shows,
    /// What the page about tuning shows.
    topic: Topic,
    last_status: Status,
    /// Whether that was in a game of our own.
    last_alone: bool,
    /// A round alone ended before its time. The log knows why.
    broke: bool,
    /// `--bot`: let the computer play solo rounds too.
    bot: bool,
    /// Stands in for the mouse in automated runs.
    fake_cursor: Option<Vec2>,
    /// And this for a button of a gamepad.
    fake_button: Option<usize>,
}

impl Menu {
    fn new(bot: bool, automated: bool) -> Self {
        Self {
            open: !bot,
            automated,
            // Some day. `drive` puts in the right one before anybody sees it.
            today: Daily::on(20_812),
            dailies: crate::daily::OPEN,
            on_today: false,
            eager: false,
            arriving: None,
            overlay: None,
            finish: false,
            chooses: false,
            layers: Vec::new(),
            deaf: 0.0,
            night: None,
            still: 0.0,
            sure: None,
            friend_code: String::new(),
            pocket: String::new(),
            copied_lobby: None,
            stranger: false,
            focus: None,
            came_from: Id::Solo,
            came_in: Id::NewLobby,
            order: Vec::new(),
            tab: Tab::default(),
            device: Device::default(),
            ask: None,
            asked: false,
            news: String::new(),
            aisle: Aisle::Car,
            filter: Filter::All,
            stock: Vec::new(),
            shelf: Shelf::Paint,
            looked: None,
            ride: None,
            mixing: None,
            asking: None,
            ringing: 0.0,
            outfit: None,
            laying_out: false,
            saves_clip: false,
            usual: None,
            locked: None,
            dealt: None,
            before: None,
            door: Door::default(),
            scroll: 0,
            record: None,
            rested: (None, 0.0),
            wanted: String::new(),
            lobby_name: String::new(),
            password: String::new(),
            reveal: false,
            host: String::new(),
            board: None,
            caret: (None, 0),
            code: String::new(),
            plate: String::new(),
            pressed: None,
            drawn: None,
            shows: Shows::default(),
            topic: Topic::Tires,
            last_status: Status::Offline,
            last_alone: false,
            broke: false,
            bot,
            fake_cursor: None,
            fake_button: None,
        }
    }

    #[cfg(test)]
    pub fn for_tests() -> Self {
        Self::new(false, true)
    }

    /// Asks who is driving, before anything else. Names nobody chose are not offered.
    pub fn greet(&mut self, settings: &mut Settings) {
        let usual = Settings::default();
        self.stranger = true;
        if settings.player_name == usual.player_name {
            settings.player_name.clear();
        }
        if settings.plate == usual.plate {
            settings.plate = Plate::new("");
        }
        self.plate = settings.plate.text();
    }

    /// What a stranger still has to fill in.
    fn missing(&self, settings: &Settings) -> Option<Id> {
        if settings.player_name.trim().is_empty() {
            Some(Id::Name)
        } else {
            self.plate.trim().is_empty().then_some(Id::Plate)
        }
    }

    /// Whether the menus lie over a round. Solo play stops behind them.
    pub fn pauses(&self) -> bool {
        self.overlay.is_some()
    }

    /// Whether the player looks around in the shop, from the menus or from a meet.
    pub fn shops(&self, screen: Screen) -> bool {
        screen == Screen::Shop || self.overlay == Some(Overlay::Shop)
    }

    /// The car on the turntable, and whether it is still locked.
    pub fn car(&self, settings: &Settings) -> (CarKind, bool) {
        if self.on_today {
            return (self.today.card.car, false);
        }
        if let Some(car) = self.dealt {
            return (car, false);
        }
        if let Some(bike) = self.ride {
            return (bike, false);
        }
        (self.locked.unwrap_or(settings.car), self.locked.is_some())
    }

    /// Choosing a celebration, so it should be shown.
    pub fn celebrating(&self) -> bool {
        self.focus == Some(Id::Part(Slot::Celebration)) || self.shelf == Shelf::Moves && self.tried().is_some()
    }

    /// The place on the wheel of emotes that is being filled, so whoever is on the stage shows it.
    pub fn emote(&self, settings: &Settings) -> Option<protocol::Emote> {
        if let Some(Id::Emote(i)) = self.focus { Some(settings.emotes.get(i)?.emote(settings)) } else { None }
    }

    /// The thing in the shop that is being looked at.
    fn tried(&self) -> Option<&'static shop::Item> {
        match self.focus {
            Some(Id::Goods(i)) => shop::ITEMS.get(i),
            Some(Id::TryOut) => shop::ITEMS.get(self.looked?).filter(|i| i.shelf() == self.shelf),
            _ => None,
        }
    }

    /// What the player has on, together with what they are looking at in the shop.
    pub fn dressed(&self, settings: &Settings) -> Outfit {
        let mut outfit = settings.outfit_in(self.car(settings).0);
        if let Some(item) = self.tried() {
            outfit.put_on(item);
        }
        if let Some(it) = &self.mixing {
            it.show(&mut outfit);
        }
        outfit
    }

    /// Which shelf is in the picture of the shop.
    pub fn shelf(&self) -> Shelf {
        self.shelf
    }

    /// The bought horn that is being tried plus one, or 0.
    pub fn tried_horn(&self) -> u8 {
        match self.tried().map(|i| i.make) {
            Some(shop::Make::Horn(which)) if self.ringing > 0.0 => which as u8 + 1,
            _ => 0,
        }
    }

    pub fn shows_settings(&self) -> bool {
        self.drawn == Some(Page::Settings) || self.board.is_some()
    }

    /// The main menu is on the screen.
    pub fn is_home(&self) -> bool {
        self.drawn == Some(Page::Main)
    }

    /// The drive of the day is on the screen.
    pub fn shows_today(&self) -> bool {
        self.drawn == Some(Page::Today)
    }

    /// Any key or button at all was pressed just now.
    pub fn is_pressed(&self) -> bool {
        self.still == 0.0
    }

    /// The microphone is being set up, so it has to be heard.
    pub fn shows_voice(&self) -> bool {
        self.drawn == Some(Page::Settings) && self.tab == Tab::Voice
    }

    /// Somebody may choose where sound comes from or goes to.
    pub fn shows_devices(&self) -> bool {
        self.drawn == Some(Page::Settings) && matches!(self.tab, Tab::Voice | Tab::Audio)
    }

    /// The player sees that the new version is ready.
    pub fn shows_update(&self) -> bool {
        self.drawn == Some(Page::Update)
    }

    /// The field that takes what is typed.
    pub fn typing(&self) -> Option<Id> {
        self.board.map(|b| b.field).or(self.focus.filter(|f| is_field(*f)))
    }

    /// How many letters are behind the caret. The letters on the screen always go to the end.
    fn after(&self) -> usize {
        if self.board.is_none() && self.caret.0.is_some() && self.caret.0 == self.typing() { self.caret.1 } else { 0 }
    }

    /// The next button that is pressed belongs to the settings.
    pub fn asks(&self) -> bool {
        self.ask.is_some() || self.asked
    }

    /// The lobby we were in last, if it is still there.
    fn can_rejoin<'a>(&self, settings: &Settings, session: &'a Session) -> Option<&'a crate::net::Left> {
        let list = &session.listing;
        let there = |code: &str| list.more > 0 || list.lobbies.iter().any(|l| l.code == code);
        session.left.as_ref().filter(|l| l.server == settings.server && there(&l.code))
    }

    /// Whom the page is about.
    fn someone(&self) -> Option<&Someone> {
        self.layers.last().and_then(|l| if let Layer::Person(who) | Layer::Report(who) = &l.0 { Some(who) } else { None })
    }

    fn page(&self, screen: Screen, status: Status) -> Option<Page> {
        Some(match (screen, self.overlay) {
            (Screen::Playing, None) => return self.finish.then_some(Page::Finish),
            _ if self.board.is_some() => Page::Board,
            _ if let Some((layer, _)) = self.layers.last() => match layer {
                Layer::Friends => Page::Friends,
                Layer::Person(_) => Page::Person,
                Layer::Add => Page::AddFriend,
                Layer::Blocked => Page::Blocked,
                Layer::Report(_) => Page::Report,
                Layer::Update => Page::Update,
                Layer::Emotes => Page::Emotes,
                Layer::Events => Page::Events,
                Layer::Rules => Page::Rules,
                Layer::Tuning => Page::Tuning,
            },
            (Screen::Playing, Some(Overlay::Pause)) => Page::Pause,
            (Screen::Playing, Some(Overlay::Shop)) => Page::Shop,
            (Screen::Playing, Some(Overlay::Settings)) | (Screen::Settings, _) => Page::Settings,
            (Screen::MainMenu, _) => Page::Main,
            (Screen::Setup, _) if self.on_today => Page::Today,
            (Screen::Setup, _) => Page::Setup,
            (Screen::Driver, _) if self.stranger => Page::Hello,
            (Screen::Driver, _) => Page::Driver,
            (Screen::Shop, _) => Page::Shop,
            (Screen::Records, _) => Page::Records,
            (Screen::Lobby, _) => match status {
                Status::Offline => match self.door {
                    Door::List => Page::Door,
                    Door::New => Page::NewLobby,
                    Door::Locked => Page::Locked,
                    Door::Host => Page::Host,
                    Door::Welcome => Page::Welcome,
                },
                Status::Connecting => Page::Connecting,
                // `Playing` only lasts a frame here, until the screen changes.
                Status::Lobby | Status::Playing => Page::Room,
                Status::Between => Page::Between,
                Status::Results => Page::Results,
            },
        })
    }
}

pub struct MenuPlugin {
    pub bot: bool,
    /// Nobody is watching, or it goes straight into a round: don't ask who is driving.
    pub busy: bool,
    /// Walk through the menus and save pictures here.
    pub shots: Option<String>,
}

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        let mut menu = Menu::new(self.bot, self.shots.is_some());
        let mut settings = app.world_mut().resource_mut::<Settings>();
        if !self.busy && !settings.introduced {
            menu.greet(&mut settings);
            app.insert_state(Screen::Driver);
        }
        app.insert_resource(menu)
        .add_systems(Startup, setup)
        .add_systems(Update, (live.after(draw), fit, video).in_set(crate::clips::Told));
        if let Some(folder) = &self.shots {
            shots::add(app, folder.clone());
        }
    }
}

fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    menu: Res<Menu>,
    settings: Res<Settings>,
    preview: Res<crate::preview::Preview>,
    film: Res<crate::flyover::Film>,
    portrait: Res<Portrait>,
    podium: Res<crate::podium::Picture>,
    mut images: ResMut<Assets<Image>>,
    mut game: ResMut<Game>,
) {
    commands.insert_resource(Fonts {
        bold: assets.load("embedded://zoomer/fonts/Kanit-BoldItalic.ttf"),
        medium: assets.load("embedded://zoomer/fonts/Kanit-MediumItalic.ttf"),
        car: preview.0.clone(),
        goods: preview.1.clone(),
        film: film.0.clone(),
        driver: portrait.0.clone(),
        podium: podium.0.clone(),
        won: images.add(drawn::won()),
        wheel: images.add(drawn::wheel(348, dial::INNER)),
        // By number, and two of those belong to no course any more: see `Road::FinalApproach`.
        courses: ["long-drive", "coast-bends", "rough-side", "midnight-spiral", "beach-boulevard", "putt-palace", "cut-up", "quarry-drop", "movie-studio", "downhill", "car-meet", "casino", "casino", "casino", "final-approach", "divot-downs", "bunker-hill", "divot-downs"]
            .map(|name| assets.load(format!("embedded://zoomer/courses/{name}.png"))),
        // All of them from the start, or they would pop in when somebody has seconds to pick.
        rules: protocol::Rule::EVERY.map(|rule| assets.load(format!("embedded://zoomer/rules/{}.png", rule.key()))),
        logo: default(),
    });
    if menu.open {
        game.begin(backdrop(settings.solo), settings.car, true);
    }
}

impl Menu {
    /// Keeps what was chosen until now, for the way back from a mode with rules of its own.
    fn remember(&mut self, was: MatchSetup) {
        if !was.is_putt() && !was.is_apart() {
            self.usual = Some(MatchSetup { evening: default(), ..was });
        }
    }
}

/// What the bot plays behind the menus: the chosen course, with fresh traffic each time.
fn backdrop(chosen: MatchSetup) -> MatchSetup {
    MatchSetup { seed: random_seed(), mode: chosen.mode, road: chosen.road, weather: chosen.weather, begins: chosen.begins, ..default() }
}

/// Short enough to read out to a friend.
fn random_seed() -> u64 {
    // Windows clocks tick in steps of 100 ns.
    1 + (crate::exact::chance() / 100) % 9999
}

// ------------------------------------------------------------------ Moves

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Move {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
}

const WHEEL_RIGHT: usize = wheel::D_PAD + 1;
const WHEEL_DOWN: usize = wheel::D_PAD + 2;
const WHEEL_LEFT: usize = wheel::D_PAD + 3;

/// G29 buttons as SDL numbers them, and those of a gamepad.
fn wheel_move(button: usize) -> Option<Move> {
    Some(match button {
        // L2, dial left.
        7 | 22 => Move::Up,
        // R2, dial right.
        6 | 21 => Move::Down,
        // Left paddle, minus.
        5 | 20 => Move::Left,
        // Right paddle, plus.
        4 | 19 => Move::Right,
        // Cross, the middle of the dial.
        0 | 23 => Move::Confirm,
        // Circle, options.
        2 | 9 => Move::Back,
        // The arrow pad, which is all that a G920 has for this.
        wheel::D_PAD => Move::Up,
        WHEEL_RIGHT => Move::Right,
        WHEEL_DOWN => Move::Down,
        WHEEL_LEFT => Move::Left,
        pad::UP | pad::STICK_UP => Move::Up,
        pad::DOWN | pad::STICK_DOWN => Move::Down,
        pad::LEFT | pad::STICK_LEFT | pad::LB => Move::Left,
        pad::RIGHT | pad::STICK_RIGHT | pad::RB => Move::Right,
        pad::A => Move::Confirm,
        pad::B | pad::MENU => Move::Back,
        _ => return None,
    })
}

#[derive(SystemParam)]
pub struct Ctx<'w> {
    menu: ResMut<'w, Menu>,
    settings: ResMut<'w, Settings>,
    game: ResMut<'w, Game>,
    session: Res<'w, Session>,
    boards: ResMut<'w, Boards>,
    friends: ResMut<'w, Friends>,
    updates: ResMut<'w, Updates>,
    clipboard: Option<ResMut<'w, Clipboard>>,
    chat: ResMut<'w, Chat>,
    labels: Res<'w, Labels>,
    controls: Res<'w, Controls>,
    voice: ResMut<'w, Voice>,
    podium: ResMut<'w, crate::podium::Shows>,
    ahead: ResMut<'w, crate::scene::Ahead>,
    screen: Res<'w, State<Screen>>,
    next: ResMut<'w, NextState<Screen>>,
    requests: MessageWriter<'w, Request>,
    sounds: MessageWriter<'w, UiSound>,
    exit: MessageWriter<'w, AppExit>,
}

impl Ctx<'_> {
    fn page(&self) -> Option<Page> {
        self.menu.page(*self.screen.get(), self.session.status)
    }

    fn backdrop(&mut self) {
        let car = self.settings.car;
        let mut chosen = self.chosen();
        // Between two events it is the next one already, so that it is laid out once it begins.
        let night = self.session.room.as_ref().and_then(|r| r.night).filter(|_| self.session.status == Status::Between);
        if let Some(event) = night.and_then(|n| n.next()) {
            (chosen.mode, chosen.road) = (event.mode.into(), sim::Road::from_index(event.road));
        }
        self.game.begin(backdrop(chosen), car, true);
    }

    /// The round these menus are about: the room's, or the one set up for playing solo.
    fn chosen(&self) -> MatchSetup {
        let alone = if self.menu.on_today { self.menu.today.setup() } else { self.settings.solo };
        self.lobby().map_or(alone, |r| r.setup)
    }

    /// The room, while it is about the next match.
    fn lobby(&self) -> Option<&Room> {
        // Also in the moment a match begins: anything else would put a show of its own over it.
        self.session.room.as_ref().filter(|_| *self.screen.get() == Screen::Lobby)
    }

    /// Pages on which the next round is chosen.
    fn choosing(&self) -> bool {
        matches!(self.page(), Some(Page::Setup | Page::Today | Page::Room | Page::Events | Page::Rules))
    }

    fn go(&mut self, screen: Screen) {
        self.menu.overlay = None;
        self.menu.focus = None;
        self.menu.scroll = 0;
        (self.menu.locked, self.menu.ride) = (None, None);
        (self.menu.asking, self.menu.mixing) = (None, None);
        self.menu.board = None;
        self.menu.layers.clear();
        // Or it is drawn once more, and takes the focus with it.
        self.menu.finish = false;
        self.menu.eager = false;
        // On the way to another screen the page stays as it is for one more frame: see `keep_today`.
        if screen == Screen::Setup {
            self.menu.on_today = false;
        }
        self.door(Door::List);
        // Whatever was tried on goes back.
        self.settings.trial = None;
        if *self.screen.get() == Screen::Playing && screen != Screen::Playing {
            self.backdrop();
        }
        self.next.set(screen);
    }

    fn door(&mut self, door: Door) {
        // There is nothing to list without a server.
        let nowhere = door == Door::List && self.settings.server.is_empty();
        self.menu.door = if nowhere { Door::Welcome } else { door };
        self.menu.password.clear();
        self.menu.reveal = false;
    }

    fn overlay(&mut self, overlay: Option<Overlay>, focus: Option<Id>) {
        self.menu.overlay = overlay;
        self.menu.focus = focus;
    }

    fn focus(&mut self, id: Id) {
        if self.menu.focus != Some(id) {
            self.menu.focus = Some(id);
            if let Id::Goods(which) = id {
                self.menu.looked = Some(which);
                if let Some(item) = shop::ITEMS.get(which) {
                    self.menu.shelf = item.shelf();
                    // Now they have seen it.
                    if self.settings.fresh.iter().any(|f| f == item.key) {
                        self.settings.fresh.retain(|f| f != item.key);
                    }
                }
            }
            if let Id::Bike(bike) = id {
                self.menu.ride = Some(bike);
            }
            if let Id::Record(_) = id {
                self.menu.record = Some(id);
            }
            self.menu.asking = None;
            self.menu.sure = None;
            self.menu.news.clear();
            // Long enough to know what it is. Tunes play to their end anyway.
            self.menu.ringing = 0.7;
            self.sounds.write(UiSound::Move);
        }
    }

    /// The session decides when a match starts and ends; the screen follows.
    fn follow_session(&mut self) {
        let now = self.session.status;
        let was = std::mem::replace(&mut self.menu.last_status, now);
        let alone = std::mem::replace(&mut self.menu.last_alone, self.session.alone);
        if now == was {
            return;
        }
        let screen = *self.screen.get();
        self.menu.board = None;
        if now == Status::Playing
            && let Some(room) = self.session.room.as_ref().filter(|r| r.hosted())
        {
            // An evening as a whole, and only once.
            let whole = MatchSetup { evening: protocol::Evening::Whole, silly: None, ..room.setup };
            match room.night {
                Some(night) if night.event == 0 => events::remember(&mut self.settings.recent, whole.tidy()),
                Some(_) => {}
                None => events::remember(&mut self.settings.recent, room.setup),
            }
        }
        let layers = self.menu.layers.len();
        if !matches!(now, Status::Lobby) {
            // There is no next match to choose here any more.
            self.menu.layers.retain(|(layer, _)| !matches!(layer, Layer::Events | Layer::Rules));
        }
        if now == Status::Offline {
            if let Some(code) = &self.session.locked {
                self.menu.wanted = code.clone();
                self.door(Door::Locked);
            } else if self.menu.door == Door::Locked {
                self.door(Door::List);
            }
        } else if now == Status::Lobby {
            self.door(Door::List);
        }
        match now {
            Status::Playing if matches!(screen, Screen::Lobby | Screen::Playing) || self.session.alone => {
                // Whoever runs the match has begun it already, with everyone in their place.
                self.go(Screen::Playing);
            }
            // Down the hill alone. What there is to see before it are pages of the lobby.
            Status::Between if self.session.alone && screen != Screen::Lobby => self.go(Screen::Lobby),
            // Nobody was with them, so the page about friends is none of their business.
            Status::Offline if alone && matches!(screen, Screen::Playing | Screen::Lobby) && self.session.error.is_some() => {
                self.menu.broke = true;
                self.go(Screen::Setup);
            }
            // The match ended, or the connection did.
            _ if was == Status::Playing && screen == Screen::Playing => {
                self.go(Screen::Lobby);
                // Somebody in the middle of a sentence goes on with it.
                if self.chat.busy {
                    self.menu.focus = Some(Id::Say);
                }
            }
            _ => {
                if matches!(now, Status::Lobby | Status::Between) && was == Status::Connecting {
                    // The room doesn't know yet what this player drives.
                    self.requests.write(Request::SetCar(self.settings.car));
                }
                // Whoever is busy on a page over it goes on there.
                if self.menu.layers.is_empty() || self.menu.layers.len() != layers {
                    self.menu.focus = None;
                }
            }
        }
    }

    /// The drive of today, also at midnight, and its start once there is an answer about the traffic.
    fn keep_today(&mut self) {
        if *self.screen.get() != Screen::Setup {
            (self.menu.on_today, self.menu.eager) = (false, false);
        }
        let day = day_of(self.boards.now());
        if self.menu.today.day != day {
            self.menu.today = Daily::on(day);
            if self.menu.on_today {
                self.boards.open_today(&self.menu.today);
                // A press that was meant for the old one doesn't start the new one.
                (self.menu.deaf, self.menu.eager) = (0.6, false);
            }
        }
    }

    /// The pages between two events change by themselves. A press that was meant for the last one, or for
    /// the car, must not pick a rule.
    fn follow_night(&mut self) {
        let between = self.session.status == Status::Between;
        let night = self.session.room.as_ref().and_then(|r| r.night).filter(|_| between).map(|n| (n.event, std::mem::discriminant(&n.stage)));
        if std::mem::replace(&mut self.menu.night, night) != night && between {
            if self.menu.focus != Some(Id::Say) {
                self.menu.focus = None;
            }
            (self.menu.sure, self.menu.deaf) = (None, 0.6);
        }
    }

    /// The next course, mode or traffic that players may choose here.
    fn step_setup(&mut self, by: i32, count: usize, step: impl Fn(&mut MatchSetup, i32)) {
        let house = self.house();
        self.edit_setup(|setup| {
            let next = (1..count as i32).find_map(|i| {
                let mut next = *setup;
                step(&mut next, by * i);
                // What a course suggests is no reason to leave it out, and neither is what only it has.
                let ways = [(false, false), (true, false), (false, true), (true, true)].into_iter().flat_map(|(a, b)| [(a, b, false), (a, b, true)]);
                ways.map(|(contact, balls, carts)| MatchSetup {
                    contact: next.contact ^ contact,
                    balls: next.balls ^ balls,
                    carts: next.carts ^ carts,
                    ..next
                })
                .find(|s| house.allows(&crate::net::to_wire(s)))
            });
            *setup = next.unwrap_or(*setup);
        });
    }

    /// What is allowed for the round that is being chosen.
    fn house(&self) -> protocol::House {
        if self.lobby().is_some() { self.session.house.clone() } else { default() }
    }

    fn room_setup(&self) -> Option<MatchSetup> {
        let room = self.session.room.as_ref()?;
        (room.you == room.host).then_some(room.setup)
    }

    /// Changes the options of the solo round or, for the host, of the room.
    fn edit_setup(&mut self, edit: impl FnOnce(&mut MatchSetup)) {
        if self.lobby().is_some() {
            let Some(was) = self.room_setup() else { return };
            let mut setup = was;
            edit(&mut setup);
            if setup != was {
                self.requests.write(Request::SetSetup(setup));
            }
        } else {
            edit(&mut self.settings.solo);
        }
    }

    /// One of the events, or a whole setup from before. The host gets it, and anybody else suggests it.
    fn choose_event(&mut self, event: protocol::Event, whole: Option<MatchSetup>) {
        if let Some(room) = self.lobby().filter(|r| r.you != r.host) {
            let mine = room.players.iter().find(|p| p.id == room.you).and_then(|p| p.suggests);
            self.requests.write(Request::Suggest((mine != Some(event)).then_some(event)));
            return;
        }
        let was = self.chosen();
        let new = match whole {
            Some(whole) => Some(MatchSetup { seed: was.seed, ..whole }),
            None => events::pick(&self.house(), was, self.menu.usual, event),
        };
        let Some(new) = new else { return };
        self.edit_setup(|s| *s = new);
        self.menu.remember(was);
        self.close_layer();
        if new.is_meet() {
            // Nobody has to be ready for it, and whoever comes later drives right in.
            if self.lobby().is_some() { self.requests.write(Request::Start); } else { self.start(); }
        }
    }

    /// The meet on the card in focus, if choosing it would begin it.
    fn meet_in_focus(&self) -> Option<sim::Road> {
        if self.page() != Some(Page::Events) || self.lobby().is_some() && self.room_setup().is_none() {
            return None;
        }
        let road = match self.menu.focus? {
            Id::Event(event) if event != protocol::Event::PARTY => sim::Road::from_index(event.road),
            Id::Recent(at) => self.settings.recent.get(usize::from(at)).filter(|s| !s.is_party())?.road,
            _ => return None,
        };
        road.is_meet().then_some(road)
    }

    /// Says that we are ready and leaves the results, for the next match with this setup.
    fn go_again(&mut self) {
        self.requests.write(Request::Back);
        if let Some(mut setup) = self.room_setup() {
            if !self.settings.same_traffic {
                setup.seed = random_seed();
            }
            self.requests.write(Request::SetSetup(setup));
        }
        self.requests.write(Request::SetReady(true));
    }

    /// Whether we hear and read them. For good, if it is known who they are.
    fn mute(&mut self, id: u8, on: bool) {
        self.voice.tune(id).muted = on;
        let players = self.session.room.iter().flat_map(|r| &r.players);
        let Some(who) = players.into_iter().find(|p| p.id == id).and_then(|p| p.who) else { return };
        let muted = &mut self.settings.muted;
        if muted.contains(&who) != on {
            muted.retain(|c| *c != who);
            if on {
                muted.truncate(MOST_MUTED - 1);
                muted.insert(0, who);
            }
        }
        self.voice.muted.retain(|i| *i != id);
    }

    /// The next board to look at.
    fn step_board(&mut self, id: Id, by: i32) -> bool {
        fn next<T: Copy + PartialEq>(all: &[T], now: T, by: i32) -> T {
            let at = all.iter().position(|x| *x == now).unwrap_or(0) as i32;
            all[(at + by).rem_euclid(all.len() as i32) as usize]
        }
        let c = &mut self.boards.choice;
        match id {
            Id::Kind => c.solo ^= true,
            Id::Crowd => c.friends ^= true,
            Id::When => c.ago = next(&[Some(0), Some(1), None], c.ago, by),
            Id::Road => c.road = next(&sim::Road::ALL, c.road, by),
            Id::Mode => {
                let normal = if sim::Road::ALL.contains(&c.road) { c.road } else { c.before };
                let all = [(normal, Mode::Golf), (sim::Road::PuttPalace, Mode::Golf), (normal, Mode::Race), (sim::Road::CutUp, Mode::Race), (sim::Road::Downhill, Mode::Race)];
                (c.road, c.mode) = next(&all, (c.road, c.mode), by);
                c.before = normal;
            }
            Id::Density => c.density = next(&[0, 1, 2, 3], c.density, by),
            Id::Harm => c.harm = next(&sim::Harm::ALL, c.harm, by),
            Id::Weather => c.weather = next(&sim::Weather::ALL, c.weather, by),
            // One vehicle is their own to begin with, or the last one they looked at.
            Id::Class => c.class = next(&[Class::Cars, Class::Bikes, Class::One(c.car.index())], c.class, by),
            Id::Car => *c = c.only(next(&CarKind::GARAGE, c.car, by)),
            _ => return false,
        }
        self.boards.look();
        (self.menu.scroll, self.menu.record) = (0, None);
        self.sounds.write(UiSound::Move);
        true
    }

    /// Left and right. Returns false if this item has nothing to step.
    fn step(&mut self, id: Id, by: i32) -> bool {
        if self.page() == Some(Page::Records) {
            return self.step_board(id, by);
        }
        match id {
            Id::Rim | Id::Strength | Id::Bright => self.turn_color(id, by),
            Id::Which => self.other_color(),
            Id::Knob(knob) => {
                let value = knob.get(&self.settings) + knob.range().2 * by as f32;
                if knob.get(&self.settings) != value {
                    knob.put(&mut self.settings, value);
                }
            }
            // In the shop and at a meet, among those that are theirs. See `change_cars`.
            Id::Car if self.menu.pauses() || matches!(self.page(), Some(Page::Shop | Page::Tuning)) => {
                if let Some(car) = self.settings.next_car(by) {
                    self.settings.car = car;
                    if self.lobby().is_some() {
                        self.requests.write(Request::SetCar(car));
                    }
                }
            }
            Id::Car => {
                let count = CarKind::GARAGE.len() as i32;
                let now = self.menu.car(&self.settings).0.spot().unwrap_or(0) as i32;
                let car = CarKind::GARAGE[(now + by).rem_euclid(count) as usize];
                // Special cars can be admired from the first day.
                self.menu.locked = (!self.settings.owns(car)).then_some(car);
                self.menu.asking = None;
                if self.menu.locked.is_some() {
                    return true;
                }
                self.settings.car = car;
                if self.lobby().is_some() {
                    self.requests.write(Request::SetCar(self.settings.car));
                }
            }
            Id::Mode => {
                let (was, usual) = (self.chosen(), self.menu.usual);
                // Nobody has a party alone.
                let order: &[i32] = if self.lobby().is_some() { &[0, 7, 1, 2, 3, 4, 5, 6] } else { &[0, 7, 1, 2, 3, 4, 6] };
                // Mini golf, Cut Up, Downhill and the meet have a road of their own, and a party has all of them.
                self.step_setup(by, order.len(), |s, by| {
                    let now = match () {
                        _ if s.is_putt() => 7,
                        _ if s.is_meet() => 6,
                        _ if s.is_party() => 5,
                        _ if s.is_downhill() => 4,
                        _ if s.is_getaway() => 3,
                        _ if s.is_cut_up() => 2,
                        _ => s.mode as i32,
                    };
                    let place = order.iter().position(|o| *o == now).unwrap_or(0) as i32;
                    let next = order[(place + by).rem_euclid(order.len() as i32) as usize];
                    s.evening = default();
                    if s.is_apart() || s.is_putt() {
                        // Nothing is known from before if the game was closed there. Its empty road is not what anybody chose.
                        *s = MatchSetup { seed: s.seed, carts: s.carts, begins: s.begins, aim_line: s.aim_line, ..usual.unwrap_or_default() };
                    }
                    if next == 5 {
                        (s.road, s.contact, s.evening) = (default(), false, protocol::Evening::Whole);
                    }
                    if let 2 | 4 | 6 | 7 = next {
                        s.road = match next {
                            2 => sim::Road::CutUp,
                            4 => sim::Road::Downhill,
                            7 => sim::Road::PuttPalace,
                            _ => sim::Road::CarMeet,
                        };
                        s.contact = s.road.contact();
                    }
                    s.mode = if let 0 | 5 | 7 = next { Mode::Golf } else { Mode::Race };
                    s.chase = next == 3;
                    if s.chase && !sim::Road::CHASES.contains(&s.road) {
                        s.road = default();
                    }
                    // A dirt track has no hole.
                    if !s.road.plays(s.mode) && next != 7 {
                        (s.road, s.contact) = (default(), sim::Road::default().contact());
                    }
                    *s = s.tidy();
                });
                self.menu.remember(was);
            }
            Id::Road => {
                let count = sim::Road::EVERY.len();
                let was = self.chosen();
                // Nobody can turn round in the quarry.
                let chase = was.is_getaway();
                self.step_setup(by, count, |s, by| {
                    if s.is_meet() {
                        let all = sim::Road::MEETS;
                        let now = all.iter().position(|r| *r == s.road).unwrap_or(0) as i32;
                        s.road = all[(now + by).rem_euclid(all.len() as i32) as usize];
                        return;
                    }
                    if chase {
                        let all = sim::Road::CHASES;
                        let now = all.iter().position(|r| *r == s.road).unwrap_or(0) as i32;
                        s.road = all[(now + by).rem_euclid(all.len() as i32) as usize];
                        return;
                    }
                    // The putting course is a mode of its own.
                    let all = sim::Road::EVERY.into_iter().filter(|r| *r != sim::Road::PuttPalace && r.plays(s.mode)).collect::<Vec<_>>();
                    let now = all.iter().position(|r| *r == s.road.listed()).unwrap_or(0) as i32;
                    s.road = all[(now + by).rem_euclid(all.len() as i32) as usize];
                    s.contact = s.road.contact();
                });
                self.menu.remember(was);
            }
            Id::Route => self.step_setup(by, 2, |s, by| {
                let all = s.road.routes();
                if let Some(now) = all.iter().position(|r| r.1 == s.road) {
                    s.road = all[(now as i32 + by).rem_euclid(all.len() as i32) as usize].1;
                }
            }),
            Id::Density => {
                let count = SPACINGS.len();
                self.step_setup(by, count, |s, by| {
                    s.density = (s.density as i32 + by).rem_euclid(count as i32) as usize;
                });
            }
            Id::Harm => self.step_setup(by, sim::Harm::ALL.len(), |s, by| {
                let next = (s.harm.index() as i32 + by).rem_euclid(sim::Harm::ALL.len() as i32);
                s.harm = sim::Harm::from_index(next as u8);
            }),
            Id::Weather => self.step_setup(by, sim::Forecast::ALL.len(), |s, by| {
                let next = (s.weather.index() as i32 + by).rem_euclid(sim::Forecast::ALL.len() as i32);
                s.weather = sim::Forecast::from_index(next as u8);
            }),
            Id::Contact => self.step_setup(by, 2, |s, _| s.contact ^= true),
            Id::Balls => self.step_setup(by, 2, |s, _| s.balls ^= true),
            Id::RoundLine => self.step_setup(by, 2, |s, _| s.aim_line ^= true),
            Id::Carts => self.step_setup(by, 2, |s, _| s.carts ^= true),
            Id::Begins => {
                let count = i32::from(protocol::SCENERIES);
                self.step_setup(by, count as usize, |s, by| s.begins = (i32::from(s.begins) + by).rem_euclid(count) as u8);
            }
            Id::Rolls => self.step_setup(by, 2, |s, _| s.mode = if s.mode == Mode::Golf { Mode::Race } else { Mode::Golf }),
            // Alone there is also the traffic of the week, which comes first.
            Id::Pattern if self.page() == Some(Page::Setup) => {
                let s = &mut *self.settings;
                let now = if s.weekly { 0 } else { 1 + i32::from(s.same_traffic) };
                let to = (now + by).rem_euclid(3);
                (s.weekly, s.same_traffic) = (to == 0, to == 2);
            }
            Id::Pattern => self.settings.same_traffic = !self.settings.same_traffic,
            Id::Shown => {
                let all = Shown::ALL;
                let to = (self.settings.shown as i32 + by).rem_euclid(all.len() as i32);
                self.settings.shown = all[to as usize];
            }
            Id::Color => {
                let Some(room) = &self.session.room else { return true };
                let taken = |c: u8| room.players.iter().any(|p| p.id != room.you && p.color == c);
                let Some(me) = room.players.iter().find(|p| p.id == room.you) else { return true };
                let count = PLAYER_COLORS.len() as i32;
                let free = (1..count)
                    .map(|i| (me.color as i32 + by * i).rem_euclid(count) as u8)
                    .find(|&c| !taken(c));
                if let Some(color) = free {
                    self.requests.write(Request::SetColor(color));
                }
            }
            Id::Preset => {
                // One more place at the end for the player's own look, if there is one.
                let now = self.settings.driver;
                let at = cast::ready_made(&now).unwrap_or(cast::CAST.len());
                if at == cast::CAST.len() {
                    self.menu.outfit = Some(now);
                }
                let count = cast::CAST.len() + usize::from(self.menu.outfit.is_some());
                let to = (at as i32 + by).rem_euclid(count as i32) as usize;
                let own = self.menu.outfit.filter(|_| to == cast::CAST.len());
                self.settings.driver = own.unwrap_or_else(|| cast::look(to));
            }
            Id::Part(slot) => {
                let s = &mut *self.settings;
                let bought = &s.bought;
                let may = |part| shop::sells(slot, part).is_none_or(|i| bought.iter().any(|b| b == i.key));
                s.driver.step_part(slot, by, may);
            }
            Id::Goods(_) | Id::Bike(_) => {
                self.next_group(by);
                return true;
            }
            Id::Style(slot) => self.settings.driver.step_style(slot, by),
            Id::Tint(slot, which) => self.settings.driver.step_color(slot, which, by),
            Id::Emote(place) => {
                let s = &mut *self.settings;
                let all = Choice::all(s);
                let Some(it) = s.emotes.get_mut(place) else { return true };
                let at = all.iter().position(|c| c == it).unwrap_or(0) as i32;
                *it = all[(at + by).rem_euclid(all.len() as i32) as usize];
            }
            Id::Tires | Id::Height | Id::Camber => self.tune(id, by),
            Id::Hidden => self.settings.hidden ^= true,
            Id::Notices => self.settings.friend_notices ^= true,
            Id::Updates => self.settings.updates ^= true,
            Id::DriversTalk => self.settings.drivers_talk ^= true,
            Id::Commentator => self.settings.commentator ^= true,
            Id::Cards => self.settings.cards ^= true,
            Id::VoiceChat => self.settings.voice ^= true,
            Id::OpenMic => self.settings.open_mic ^= true,
            Id::VoiceEffects => {
                let all = VoiceEffects::ALL;
                let at = self.settings.voice_effects as i32;
                self.settings.voice_effects = all[(at + by).rem_euclid(all.len() as i32) as usize];
            }
            Id::Microphone => {
                let next = another(&self.voice.microphones, &self.settings.microphone, true, by);
                self.settings.microphone = next;
            }
            Id::Speakers => {
                self.settings.speakers = another(&self.voice.speakers, &self.settings.speakers, false, by);
            }
            Id::Hear => {
                let Some(room) = self.session.room.as_ref().filter(|r| r.you == r.host) else { return true };
                let all = [Hear::Natural, Hear::All, Hear::Nearby, Hear::Off];
                let at = all.iter().position(|h| *h == room.hear).unwrap_or(0) as i32;
                self.requests.write(Request::SetHear(all[(at + by).rem_euclid(4) as usize]));
            }
            // None, and then every number of every skill.
            Id::Bots if self.page() == Some(Page::Setup) => {
                let (most, all) = (i32::from(self.settings.solo.seats()) - 1, protocol::Skill::ALL);
                let Bots { count, skill } = self.settings.rivals;
                // Nobody goes down the hill for the leaderboards. The police are needed.
                let none = i32::from(self.settings.solo.is_downhill());
                let now = if count == 0 && none == 1 { 0 } else { skill as i32 * most + i32::from(count.max(1)).min(most) - 1 + none };
                let next = (now + by).rem_euclid(all.len() as i32 * most + none) - none;
                self.settings.rivals = if next < 0 { Bots { count: 0, skill } } else { Bots { count: (next % most + 1) as u8, skill: all[(next / most) as usize] } };
            }
            Id::Bots => {
                let Some(room) = self.session.room.as_ref().filter(|r| r.you == r.host) else { return true };
                let (most, all) = (room.seats.saturating_sub(1).max(1) as i32, protocol::Skill::ALL);
                let Bots { count, skill } = room.bots;
                let now = if count == 0 { 0 } else { skill as i32 * most + count as i32 };
                let bots = match (now + by).rem_euclid(all.len() as i32 * most + 1) {
                    0 => Bots { count: 0, skill },
                    n => Bots { count: ((n - 1) % most + 1) as u8, skill: all[((n - 1) / most) as usize] },
                };
                self.requests.write(Request::SetBots(bots));
            }
            // Without voices there is nothing to turn up.
            Id::Person(_) if !self.settings.voice || !self.session.house.voice => return false,
            Id::Person(id) => {
                let tuned = self.voice.tune(id);
                tuned.volume = (tuned.volume + 0.25 * by as f32).clamp(0.0, 2.0);
                self.mute(id, false);
            }
            Id::Fullscreen => self.settings.fullscreen ^= true,
            Id::Vsync => self.settings.vsync ^= true,
            Id::Fps => self.settings.fps ^= true,
            Id::AimLine => self.settings.aim_line ^= true,
            Id::Lighter => self.settings.lighter ^= true,
            Id::RiderStick => self.settings.rider_stick ^= true,
            Id::Quick => self.settings.quick ^= true,
            Id::Units => {
                self.settings.units = match self.settings.units {
                    Units::Standard => Units::Metric,
                    Units::Metric => Units::Standard,
                };
            }
            Id::BindDevice => {
                self.menu.device = keys::step(self.menu.device, by);
                self.menu.news.clear();
            }
            Id::SwapPedals => self.settings.swap_pedals ^= true,
            Id::BigBass => self.settings.big_bass ^= true,
            Id::View => self.settings.view = self.settings.view.step(by),
            Id::Manual => self.settings.manual ^= true,
            Id::Handling => {
                let all = [Help::Relaxed, Help::Normal, Help::Sim];
                let at = all.iter().position(|h| *h == self.settings.handling).unwrap_or(1) as i32;
                self.settings.handling = all[(at + by).rem_euclid(3) as usize];
            }
            Id::Motion => {
                let all = [Effects::Full, Effects::Reduced, Effects::Off];
                let at = all.iter().position(|e| *e == self.settings.effects).unwrap_or(0);
                self.settings.effects = all[(at as i32 + by).rem_euclid(3) as usize];
            }
            _ => return false,
        }
        self.sounds.write(UiSound::Move);
        true
    }

    fn confirm(&mut self, id: Id) {
        // All of the colors, the ready-made ones and those of the wheel.
        if let Id::Tint(slot, which) = id
            && slot.takes_dye()
        {
            return self.open_wheel(dial::Of::Cloth(slot, which));
        }
        // Goes through the style and the colors of a part and back to it.
        if let Id::Part(slot) | Id::Style(slot) | Id::Tint(slot, _) = id {
            if matches!(id, Id::Part(_)) && !self.settings.driver.styles(slot).is_empty() {
                return self.focus(Id::Style(slot));
            }
            let next = if let Id::Tint(_, i) = id { i + 1 } else { 0 };
            let more = next < self.settings.driver.part(slot).color_count();
            return self.focus(if more { Id::Tint(slot, next) } else { Id::Part(slot) });
        }
        if let Id::Goods(which) = id {
            return self.choose(which);
        }
        if let Id::Chip(color) = id {
            return self.take_ready_made(color);
        }
        if id == Id::PaintIt {
            return self.take_color();
        }
        if let Id::Bike(bike) = id {
            return if self.settings.owns(bike) { self.take(bike) } else { self.buy_car(bike) };
        }
        if let (Id::Car, Some(car)) = (id, self.menu.locked.filter(|c| shop::price(*c).is_some())) {
            return self.buy_car(car);
        }
        if let Id::Person(id) = id {
            if matches!(self.page(), Some(Page::Room | Page::Results | Page::Pause)) {
                let players = self.session.played().into_iter().flat_map(|r| &r.players);
                let who = players.into_iter().find(|p| p.id == id).map(|p| Someone { code: p.who, seat: Some(id), name: p.name.clone() });
                return who.into_iter().for_each(|who| self.open_layer(Layer::Person(who)));
            }
            let on = !self.voice.tuned(id).muted;
            self.mute(id, on);
            self.sounds.write(UiSound::Move);
            return;
        }
        if matches!(id, Id::Knob(_) | Id::Rim | Id::Strength | Id::Bright) || self.step(id, 1) {
            return;
        }
        if matches!(id, Id::Back) {
            return self.back();
        }
        self.sounds.write(UiSound::Confirm);
        if self.page() == Some(Page::Main) {
            self.menu.came_from = id;
        }
        match id {
            Id::Solo => self.go(Screen::Setup),
            Id::Today => {
                self.go(Screen::Setup);
                self.menu.on_today = true;
                self.boards.open_today(&self.menu.today);
            }
            Id::StartToday if self.boards.looking(&self.menu.today, &self.settings) => self.menu.eager = true,
            Id::StartToday => self.start_today(),
            Id::TodayBoard => {
                self.menu.record = None;
                self.go(Screen::Records);
            }
            Id::Multiplayer => self.go(Screen::Lobby),
            Id::OpenFriends => self.open_layer(Layer::Friends),
            Id::AddFriend => {
                self.menu.friend_code.clear();
                self.open_layer(Layer::Add);
            }
            Id::Events => self.open_events(),
            Id::OpenRules => self.open_layer(Layer::Rules),
            Id::Event(event) => self.choose_event(event, None),
            Id::Recent(at) => {
                if let Some(setup) = self.settings.recent.get(usize::from(at)).copied() {
                    self.choose_event(crate::net::to_wire(&setup).event(), Some(setup));
                }
            }
            Id::Mute | Id::MakeHost | Id::LetGo => self.about_seat(id),
            Id::OpenBlocked => self.open_layer(Layer::Blocked),
            Id::Report => {
                if let Some(who) = self.menu.someone().cloned() {
                    self.open_layer(Layer::Report(who));
                }
            }
            Id::ReportFor(why) => {
                if let Some(about) = self.menu.someone().and_then(|w| w.seat) {
                    self.requests.write(Request::Report(about, why));
                    self.close_layer();
                    self.menu.focus = Some(Id::Back);
                }
            }
            Id::Pal(code) => {
                let code = Code(code);
                let all = self.friends.entries(&self.session).into_iter().chain(self.friends.blocked());
                let name = all.into_iter().find(|e| e.code == code).map(|e| e.name);
                self.open_layer(Layer::Person(Someone { code: Some(code), seat: None, name: name.unwrap_or_default() }));
            }
            Id::CopyCode => self.copy_code(),
            Id::CopyLobby => self.copy_lobby(),
            Id::Paste => {
                self.menu.focus = Some(Id::FriendCode);
                self.paste();
                self.menu.focus = Some(if Code::read(&self.menu.friend_code).is_some() { Id::AskCode } else { Id::FriendCode });
            }
            Id::PasteInvite => self.paste_invite(),
            Id::FriendCode | Id::AskCode => match Code::read(&self.menu.friend_code) {
                Some(code) => {
                    if self.friends.ask(code, "") {
                        self.menu.friend_code.clear();
                    }
                }
                None if self.menu.friend_code.is_empty() => {}
                None => self.friends.problem = Some("That is no friend code. It has 28 letters and numbers. Is one missing, or wrong?".into()),
            },
            Id::Ask | Id::TakeInvitation | Id::Follow | Id::Invite | Id::SayYes | Id::SayNo | Id::TakeBack | Id::Remove | Id::Block | Id::Unblock => {
                self.about_someone(id);
            }
            Id::OpenUpdate => {
                self.updates.ask();
                self.open_layer(Layer::Update);
            }
            Id::TakeUpdate => self.updates.take(),
            Id::StopUpdate => self.updates.stop(),
            Id::NotNow => self.back(),
            // Not in automated runs, which leave the computer alone.
            Id::OpenPage if !self.menu.automated => ::update::open_page(),
            Id::OpenDriver => {
                self.menu.before = None;
                self.go(Screen::Driver);
            }
            Id::OpenEmotes => self.open_layer(Layer::Emotes),
            Id::OpenTuning => {
                self.menu.topic = Topic::Tires;
                self.open_layer(Layer::Tuning);
            }
            Id::Stock => self.stock(),
            Id::OpenBoards => {
                self.boards.open(&self.settings);
                self.menu.record = None;
                self.go(Screen::Records);
            }
            Id::DriveThis => {
                let car = self.boards.car_for(&self.settings);
                match self.boards.week_shown() {
                    Some(week) => {
                        let setup = self.boards.setup();
                        self.menu.broke = false;
                        self.game.begin_same(setup, Some(week), car);
                        self.go(Screen::Playing);
                    }
                    // Its traffic comes with the round itself.
                    None => {
                        if let Some(Id::Record(at)) = self.menu.record {
                            self.boards.drive(at.into(), car);
                        }
                    }
                }
            }
            Id::Record(at) => {
                self.menu.record = Some(id);
                self.boards.watch(at.into());
            }
            Id::Shop => self.enter_shop(),
            Id::Meet => match self.menu.missing(&self.settings) {
                Some(field) => self.menu.focus = Some(field),
                None => {
                    self.settings.introduced = true;
                    self.settings.clamp();
                    self.menu.stranger = false;
                    self.menu.came_from = Id::Solo;
                    self.go(Screen::MainMenu);
                }
            },
            Id::AsBefore => {
                if let Some(before) = self.menu.before.take() {
                    self.settings.driver = before;
                    self.menu.outfit = Some(before);
                    self.menu.focus = Some(Id::Randomize);
                }
            }
            Id::Randomize => {
                self.menu.before.get_or_insert(self.settings.driver);
                self.settings.driver = Character::random(Dice::new().next());
                self.menu.outfit = Some(self.settings.driver);
            }
            Id::OpenSettings if self.menu.overlay.is_some() => {
                self.overlay(Some(Overlay::Settings), None);
            }
            Id::OpenSettings => self.go(Screen::Settings),
            Id::Quit => {
                self.exit.write(AppExit::Success);
            }
            Id::Start => self.start(),
            Id::NextCourse => self.next_course(),
            Id::ThisBoard => {
                match &self.game.daily {
                    Some(d) => self.boards.open_today(d),
                    None => self.boards.open_on(&self.game.world, self.game.density, self.settings.drives()),
                }
                self.menu.record = None;
                self.menu.came_from = Id::OpenBoards;
                self.go(Screen::Records);
            }
            Id::NewLobby => {
                self.menu.came_in = Id::NewLobby;
                self.door(Door::New);
                self.menu.focus = None;
            }
            Id::Eye => {
                self.menu.reveal ^= true;
                // Whoever was typing goes on with it.
                if matches!(self.page(), Some(Page::Door | Page::NewLobby | Page::Locked)) {
                    self.menu.focus = Some(Id::Password);
                }
            }
            Id::Create => {
                let password = protocol::Password(self.menu.password.clone());
                self.requests.write(Request::Open { name: self.menu.lobby_name.clone(), password });
            }
            Id::Lobby(_) => {
                let lobbies = &self.session.listing.lobbies;
                let Some(lobby) = lobbies.iter().find(|l| lobby_id(l) == Some(id)).cloned() else { return };
                self.menu.came_in = id;
                if lobby.locked {
                    self.menu.wanted = lobby.code;
                    self.door(Door::Locked);
                    self.menu.focus = None;
                } else {
                    self.requests.write(Request::Join(lobby.code));
                }
            }
            Id::Rejoin => {
                let Some(left) = self.menu.can_rejoin(&self.settings, &self.session) else { return };
                let code = left.code.clone();
                let locked = self.session.listing.lobbies.iter().any(|l| l.code == code && l.locked);
                self.join(code, locked);
            }
            Id::Elsewhere => {
                self.menu.host = self.settings.server.clone();
                self.door(Door::Host);
                self.menu.focus = None;
            }
            // Nothing has gone to any server before this.
            Id::Home => {
                self.settings.server = crate::net::HOME.into();
                self.menu.came_in = Id::NewLobby;
                self.door(Door::List);
                self.menu.focus = None;
            }
            Id::HomeBoards => {
                self.settings.server = crate::net::HOME.into();
                self.boards.look();
                self.menu.focus = None;
            }
            Id::Host | Id::Visit => {
                if let Some((server, code)) = parse_invite(&self.menu.host) {
                    self.settings.server = server;
                    self.menu.code = code.clone();
                    self.menu.came_in = Id::Code;
                    self.door(Door::List);
                    self.menu.focus = None;
                    self.requests.write(Request::Join(code));
                } else if crate::net::known_as(&self.menu.host).is_some() {
                    self.settings.server = self.menu.host.trim().into();
                    self.menu.came_in = Id::NewLobby;
                    self.door(Door::List);
                    self.menu.focus = None;
                }
            }
            // Of the whole server.
            Id::Password | Id::Unlock if self.page() == Some(Page::Door) => {
                if !self.menu.password.is_empty() && !self.session.listing.checking {
                    let password = protocol::Password(std::mem::take(&mut self.menu.password));
                    self.requests.write(Request::Knock(password));
                }
            }
            Id::Password | Id::Unlock => {
                if !self.menu.password.is_empty() {
                    let password = protocol::Password(self.menu.password.clone());
                    self.requests.write(Request::Unlock { code: self.menu.wanted.clone(), password });
                }
            }
            Id::Key(c) => self.enter(c),
            Id::Erase => self.erase(),
            Id::Shift => self.menu.board.iter_mut().for_each(|b| b.capitals ^= true),
            Id::Done => {
                if let Some(board) = self.menu.board.take() {
                    self.menu.focus = Some(board.next);
                }
            }
            Id::Code | Id::Join => {
                if !self.menu.code.is_empty() {
                    self.menu.came_in = Id::Code;
                    self.requests.write(Request::Join(self.menu.code.clone()));
                }
            }
            Id::Say => {
                let text = std::mem::take(&mut self.chat.text);
                self.chat.newest();
                self.requests.write(Request::Say(protocol::Say::Text(text)));
            }
            Id::Ready => {
                let ready = self.session.room.as_ref().is_some_and(|room| {
                    room.players.iter().any(|p| p.id == room.you && p.ready)
                });
                self.requests.write(Request::SetReady(!ready));
            }
            Id::StartMatch => {
                if !self.settings.same_traffic {
                    self.edit_setup(|s| s.seed = random_seed());
                }
                // Pressing Start is how the host says they are ready.
                self.requests.write(Request::SetReady(true));
                self.requests.write(Request::Start);
            }
            Id::Countdown => {
                let on = self.session.starts_in.is_none();
                if on {
                    self.go_again();
                }
                self.requests.write(Request::Countdown(on));
            }
            Id::Again if self.session.alone => self.start(),
            Id::Else if self.session.alone => {
                self.requests.write(Request::Leave);
                self.go(Screen::Setup);
            }
            Id::Leave if self.session.alone && (self.session.status != Status::Between || self.menu.sure == Some(id)) => {
                self.menu.sure = None;
                self.requests.write(Request::Leave);
                self.go(Screen::MainMenu);
            }
            Id::Again => self.go_again(),
            Id::Else => {
                self.requests.write(Request::Back);
                self.menu.layers.clear();
                self.open_events();
            }
            Id::Rule(which) => drop(self.requests.write(Request::PickRule(which))),
            Id::Cheer(which) => {
                if let Some(choice) = self.settings.emotes.get(usize::from(which)) {
                    self.podium.cheer(choice.emote(&self.settings), &self.session, &mut self.requests);
                }
            }
            Id::Watch => drop(self.requests.write(Request::Watch(true))),
            Id::Unwatch => {
                self.overlay(None, None);
                self.requests.write(Request::Watch(false));
            }
            Id::CloseMeet if self.menu.sure != Some(id) => self.menu.sure = Some(id),
            Id::CloseMeet => {
                self.menu.sure = None;
                self.overlay(None, None);
                self.requests.write(Request::CloseMeet);
            }
            Id::ToLobby => drop(self.requests.write(Request::Back)),
            // Often there is nothing else to choose there, and any press would end their evening.
            Id::Leave if self.session.status == Status::Between && self.menu.sure != Some(id) => self.menu.sure = Some(id),
            Id::Leave => {
                self.menu.sure = None;
                self.requests.write(Request::Leave);
            }
            Id::Tab(tab) => self.menu.tab = tab,
            Id::Bind(action, slot) => keys::ask(self, action, slot),
            Id::ResetBind(action) => keys::reset(self, action),
            Id::ResetBinds => keys::reset_all(self),
            Id::Aisle(aisle) => self.open_aisle(aisle),
            Id::Filter(filter) => self.set_filter(filter),
            Id::TryOut => self.try_out(),
            Id::Resume => self.overlay(None, None),
            Id::SaveClip => self.menu.saves_clip = true,
            // A match goes on, and we join it again.
            Id::Restart if self.game.world.is_guided() && self.game.wreck.is_some() => {
                if highway::may_go_again(&self.game, &self.session) {
                    let near = highway::nearest(&self.game, &self.session);
                    self.game.go_again(near);
                }
            }
            Id::WatchOthers => highway::next(&mut self.game, &self.session),
            Id::Restart => {
                let car = self.settings.drives();
                self.game.again(car);
                self.overlay(None, None);
            }
            Id::QuitToMenu if self.settings.trial.is_some() => self.back_to_shop(),
            // The others go on without them, so not by accident.
            Id::QuitToMenu if self.session.status == Status::Playing && !self.session.alone && self.menu.sure != Some(id) => {
                self.menu.sure = Some(id);
            }
            Id::QuitToMenu => {
                self.menu.sure = None;
                if self.session.status != Status::Offline {
                    self.requests.write(Request::Leave);
                }
                self.go(if self.game.is_watching() { Screen::Records } else { Screen::MainMenu });
            }
            _ => {}
        }
    }

    /// A round alone, as it is set up.
    fn start(&mut self) {
        self.menu.broke = false;
        let solo = self.settings.solo;
        if solo.is_meet() && self.page() == Some(Page::Setup) {
            // Nothing has made its place yet if it was only just chosen, and the picture would stand still meanwhile.
            let (road, mode) = (solo.road, solo.tidy().mode);
            let laid = (self.game.world.road, self.game.world.mode) == (road, mode);
            if !laid && !self.ahead.is_ready(road, mode) {
                self.menu.arriving = Some(solo);
                return;
            }
        }
        let clock = self.settings.against_clock();
        // Mini golf, Cut Up and a run against the clock have no traffic to choose, so they always count.
        let ranked = if solo.is_putt() { solo.carts } else { solo.is_cut_up() || clock || self.settings.weekly && !solo.is_apart() };
        let week = self.boards.layout().filter(|_| ranked);
        if week.is_none() && !self.settings.same_traffic || solo.is_cut_up() {
            self.settings.solo.seed = random_seed();
        }
        let (mut setup, car, bot) = (self.settings.solo, self.settings.car, self.menu.bot);
        if clock {
            // Without the ball.
            setup.mode = Mode::Race;
        }
        if setup.is_getaway() || setup.is_downhill() && !clock || setup.road == sim::Road::Casino || setup.road.is_dirt() {
            // Everybody takes a turn, gets something drawn or dealt, or has others to beat, so it needs a referee: see `net::Request::Alone`.
            let bots = if setup.is_meet() { protocol::Bots { count: 0, ..default() } } else { protocol::Bots { count: self.settings.rivals.count.max(1), ..self.settings.rivals } };
            self.requests.write(Request::Alone(setup, bots));
            return;
        }
        events::remember(&mut self.settings.recent, setup);
        match week {
            Some(week) => self.game.begin_week(setup, week, car, bot),
            None => self.game.begin(setup, car, bot),
        }
        self.go(Screen::Playing);
    }

    /// The drive of the day. What the player has set up and drives stays as it is.
    fn start_today(&mut self) {
        let (d, bot) = (self.menu.today, self.menu.bot);
        self.game.begin_daily(d, self.boards.layout_of(d.week), bot);
        self.go(Screen::Playing);
    }

    /// From the end of a round straight on to the course after it, with all else as it was.
    fn next_course(&mut self) {
        let (road, mode, density) = (self.game.road, self.game.mode, self.game.density);
        let solo = &mut self.settings.solo;
        solo.road = road;
        // They may have been changed on the road.
        (solo.mode, solo.density) = (mode, density);
        self.step(Id::Road, 1);
        // See `results::next_course`.
        for _ in sim::Road::EVERY {
            if self.settings.solo.road.is_dirt() {
                self.step(Id::Road, 1);
            }
        }
        self.start();
    }

    /// Begins at what is chosen now, if it has a card.
    fn open_events(&mut self) {
        self.open_layer(Layer::Events);
        // From the results, too, it is about the lobby.
        let now = self.session.room.as_ref().map_or(self.settings.solo, |r| r.setup);
        self.menu.focus = Some(Id::Event(crate::net::to_wire(&now).event()));
    }

    fn open_layer(&mut self, layer: Layer) {
        self.friends.look();
        let focus = self.menu.focus.take();
        self.menu.layers.push((layer, focus));
        (self.menu.scroll, self.menu.sure) = (0, None);
        self.sounds.write(UiSound::Confirm);
    }

    fn close_layer(&mut self) {
        self.friends.look();
        self.menu.focus = self.menu.layers.pop().and_then(|l| l.1);
        (self.menu.scroll, self.menu.sure) = (0, None);
    }

    /// What can be done about whoever sits in the lobby with us, whether we know who they are or not.
    fn about_seat(&mut self, id: Id) {
        let Some(seat) = self.menu.someone().and_then(|w| w.seat) else { return };
        if id == Id::Mute {
            let on = !self.voice.tuned(seat).muted;
            return self.mute(seat, on);
        }
        if self.menu.sure != Some(id) {
            self.menu.sure = Some(id);
            return;
        }
        self.requests.write(if id == Id::LetGo { Request::Remove(seat) } else { Request::MakeHost(seat) });
        self.close_layer();
    }

    /// One of the choices on the page about a person.
    fn about_someone(&mut self, id: Id) {
        let Some(Someone { code: Some(code), name, .. }) = self.menu.someone().cloned() else { return };
        // These can't be undone, or not without the other one.
        let leaves = id == Id::Follow && self.session.room.is_some();
        if (leaves || matches!(id, Id::Remove | Id::Block)) && self.menu.sure != Some(id) {
            self.menu.sure = Some(id);
            return;
        }
        self.menu.sure = None;
        match id {
            Id::Ask => drop(self.friends.ask(code, &name)),
            Id::SayYes => drop(self.friends.say_yes(code)),
            Id::SayNo => self.friends.say_no(code),
            Id::TakeBack | Id::Remove => self.friends.remove(code),
            Id::Block => self.friends.block(code, &name),
            Id::Unblock => self.friends.unblock(code),
            Id::Invite => self.friends.invite(code),
            Id::TakeInvitation => self.friends.accept(code),
            Id::Follow => {
                if let Some(protocol::Spot::Room { code, locked, .. }) = self.friends.spot(code).cloned() {
                    self.join(code, locked);
                }
            }
            _ => {}
        }
        // What was chosen is gone from the page now.
        self.menu.focus = None;
    }

    /// Into a lobby from any page, by the way everyone takes.
    fn join(&mut self, code: String, locked: bool) {
        let ask = locked && self.session.room.is_none();
        self.go(Screen::Lobby);
        if ask {
            self.menu.wanted = code;
            self.door(Door::Locked);
        } else {
            // If it is locked, the server says so, and the page for that opens then.
            self.requests.write(Request::Join(code));
        }
    }

    fn copy_code(&mut self) {
        let Some(code) = self.friends.code() else { return };
        let copied = match &mut self.clipboard {
            _ if self.menu.automated => {
                self.menu.pocket = code.to_string();
                true
            }
            Some(clipboard) => clipboard.set_text(code.to_string()).is_ok(),
            None => false,
        };
        (self.friends.done, self.friends.problem) = match copied {
            true => (Some("Copied. Send it to a friend.".into()), None),
            false => (None, Some("The clipboard can't be used right now.".into())),
        };
    }

    fn copy_lobby(&mut self) {
        let Some(room) = &self.session.room else { return };
        let code = room.code.to_uppercase();
        let server = self.settings.server.trim();
        let text = if server.is_empty() { code } else { format!("{server}#{code}") };
        let copied = match &mut self.clipboard {
            _ if self.menu.automated => {
                self.menu.pocket = text;
                true
            }
            Some(clipboard) => clipboard.set_text(text).is_ok(),
            None => false,
        };
        self.menu.copied_lobby = Some((copied, 4.0));
    }

    fn read_clipboard(&mut self) -> Option<String> {
        match &mut self.clipboard {
            _ if self.menu.automated => Some(self.menu.pocket.clone()),
            // On the systems this game runs on, the answer is there at once.
            Some(clipboard) => Some(clipboard.fetch_text().poll_result().and_then(Result::ok).unwrap_or_default()),
            None => None,
        }
    }

    /// An invitation that was pasted among the lobbies. To another server only after they have seen which one:
    /// whoever runs it sees where they connect from.
    fn invited(&mut self, server: String, code: String) {
        if crate::net::known_as(&server) == crate::net::known_as(&self.settings.server) {
            self.menu.code = code;
            self.menu.focus = Some(Id::Join);
        } else {
            self.menu.host = format!("{server}#{code}");
            self.door(Door::Host);
            self.menu.focus = Some(Id::Visit);
        }
    }

    /// Pastes a `server#CODE` invite, bare lobby code, or server address from the clipboard.
    fn paste_invite(&mut self) {
        let Some(text) = self.read_clipboard() else { return };
        let trimmed = text.trim();
        if self.page() == Some(Page::Host) {
            if let Some((server, code)) = parse_invite(trimmed) {
                self.menu.host = format!("{server}#{code}");
                self.menu.focus = Some(Id::Visit);
            } else if crate::net::known_as(trimmed).is_some() {
                self.menu.host = trimmed.chars().take(SERVER_LENGTH).collect();
                self.menu.focus = Some(Id::Visit);
            } else {
                self.menu.focus = Some(Id::Host);
            }
            return;
        }
        if let Some((server, code)) = parse_invite(trimmed) {
            self.invited(server, code);
        } else if let Some(code) = protocol::clean_code(trimmed) {
            self.menu.code = code;
            self.menu.focus = Some(Id::Join);
        } else {
            self.menu.focus = Some(Id::Code);
        }
    }

    /// Puts what was copied elsewhere into the field.
    fn paste(&mut self) {
        let Some(text) = self.read_clipboard() else { return };
        match self.menu.typing() {
            Some(Id::FriendCode) => self.menu.friend_code.clear(),
            Some(Id::HexCode) => self.menu.mixing.iter_mut().for_each(|it| it.typed.clear()),
            Some(Id::Host) => self.menu.host.clear(),
            Some(Id::Code) => {
                if let Some((server, code)) = parse_invite(&text) {
                    self.invited(server, code);
                    return;
                }
                if let Some(code) = protocol::clean_code(text.trim()) {
                    self.menu.code = code;
                    self.menu.focus = Some(Id::Join);
                    return;
                }
                self.menu.code.clear();
            }
            _ => {}
        }
        self.keep_caret();
        text.chars().take(300).for_each(|c| self.enter(c));
    }

    fn back(&mut self) {
        let Some(page) = self.page().filter(|p| *p != Page::Finish) else {
            self.overlay(Some(Overlay::Pause), None);
            self.sounds.write(UiSound::Confirm);
            return;
        };
        self.sounds.write(UiSound::Back);
        if self.menu.mixing.is_some() && matches!(page, Page::Shop | Page::Driver) {
            return self.close_wheel();
        }
        if page == Page::Settings {
            crate::boards::left_settings(&mut self.boards);
        }
        match page {
            // Too easy to hit by accident, so the first press only points at it.
            Page::Main | Page::Hello => self.menu.focus = Some(Id::Quit),
            // The lobby is right behind them.
            Page::Results | Page::Between if self.session.alone && (page == Page::Results || self.menu.sure == Some(Id::Leave)) => {
                self.menu.sure = None;
                self.requests.write(Request::Leave);
                self.go(Screen::Setup);
            }
            Page::Results => drop(self.requests.write(Request::Back)),
            Page::Room if self.menu.focus != Some(Id::Leave) => self.menu.focus = Some(Id::Leave),
            Page::Between if self.menu.sure != Some(Id::Leave) => (self.menu.focus, self.menu.sure) = (Some(Id::Leave), Some(Id::Leave)),
            Page::Room | Page::Between | Page::Connecting => {
                self.requests.write(Request::Leave);
                // They came from there, and not from the lobby.
                if page == Page::Connecting && self.session.alone {
                    self.go(Screen::Setup);
                }
            }
            Page::Settings if self.menu.overlay.is_some() => {
                self.overlay(Some(Overlay::Pause), Some(Id::OpenSettings));
            }
            Page::Shop if self.menu.pauses() => {
                (self.menu.asking, self.menu.ride, self.menu.scroll) = (None, None, 0);
                self.overlay(Some(Overlay::Pause), Some(Id::Shop));
            }
            // Or the round would begin over the main menu.
            Page::Setup | Page::Today if self.session.alone && self.session.status == Status::Connecting => {
                self.requests.write(Request::Leave);
                self.go(Screen::MainMenu);
            }
            Page::Setup | Page::Today | Page::Driver | Page::Shop | Page::Records | Page::Door | Page::Settings => self.go(Screen::MainMenu),
            Page::Welcome => self.go(Screen::MainMenu),
            Page::Host if self.settings.server.is_empty() => {
                self.door(Door::Welcome);
                self.menu.focus = Some(Id::Elsewhere);
            }
            Page::Host => {
                self.door(Door::List);
                self.menu.focus = None;
            }
            Page::NewLobby | Page::Locked => {
                self.door(Door::List);
                self.menu.focus = Some(self.menu.came_in);
            }
            Page::Board => self.menu.focus = self.menu.board.take().map(|b| b.field),
            Page::Pause => self.overlay(None, None),
            // Taken care of above.
            Page::Finish => {}
            Page::Friends | Page::Person | Page::AddFriend | Page::Blocked | Page::Report | Page::Emotes | Page::Events | Page::Rules | Page::Tuning => self.close_layer(),
            Page::Update => {
                // Not asked again about this one. The main menu still has it.
                if let Step::Out(offer) = &self.updates.step {
                    self.settings.not_now = offer.name();
                }
                self.close_layer();
            }
        }
    }

    /// The text being edited, how long it may get, and which characters fit.
    fn field(&mut self) -> Option<(&mut String, usize, fn(char) -> Option<char>)> {
        let printable: fn(char) -> Option<char> = |c| (!c.is_control()).then_some(c);
        Some(match self.menu.typing()? {
            Id::Code => (&mut self.menu.code, 8, |c| {
                c.is_ascii_alphanumeric().then(|| c.to_ascii_uppercase())
            }),
            Id::FriendCode => (&mut self.menu.friend_code, 40, |c| {
                (c.is_ascii_alphanumeric() || c == '-').then(|| c.to_ascii_uppercase())
            }),
            Id::Name => (&mut self.settings.player_name, NAME_LENGTH, printable),
            Id::Say => (&mut self.chat.text, protocol::MAX_SAY, printable),
            Id::LobbyName => (&mut self.menu.lobby_name, protocol::LOBBY_NAME_LENGTH, printable),
            Id::Password => (&mut self.menu.password, protocol::PASSWORD_LENGTH, printable),
            Id::Plate => (&mut self.menu.plate, plate::LENGTH, plate::fits),
            Id::HexCode => (&mut self.menu.mixing.as_mut()?.typed, dial::CODE, |c| c.is_ascii_hexdigit().then(|| c.to_ascii_uppercase())),
            Id::Host => (&mut self.menu.host, SERVER_LENGTH + 1 + protocol::CODE_LENGTH, |c| c.is_ascii_graphic().then_some(c)),
            Id::Server => (&mut self.settings.server, SERVER_LENGTH, |c| {
                (c.is_ascii_graphic()).then_some(c)
            }),
            _ => return None,
        })
    }

    /// Types one character, if it fits.
    fn enter(&mut self, c: char) {
        let c = if self.menu.board.is_some_and(|b| b.capitals) { c.to_ascii_uppercase() } else { c };
        let after = self.menu.after();
        // A whole code is there to begin with, and makes room for the next one.
        if self.menu.typing() == Some(Id::HexCode)
            && let Some(it) = self.menu.mixing.as_mut().filter(|it| it.typed.len() == dial::CODE && c.is_ascii_hexdigit())
        {
            it.typed.clear();
        }
        if let Some((text, length, fits)) = self.field()
            && let Some(c) = fits(c)
            && text.chars().count() < length
        {
            text.insert(caret(text, after), c);
        }
    }

    /// Takes away the letter before the caret.
    fn erase(&mut self) {
        let after = self.menu.after();
        if let Some((text, ..)) = self.field()
            && let Some((at, _)) = text[..caret(text, after)].char_indices().next_back()
        {
            text.remove(at);
        }
    }

    /// Moves the caret, or takes away the letter behind it. False if the key does nothing of that here.
    fn edit(&mut self, key: KeyCode, far: bool) -> bool {
        if self.menu.board.is_some() {
            return false;
        }
        let after = self.menu.after();
        let Some((text, ..)) = self.field() else { return false };
        let count = text.chars().count();
        let to = match key {
            KeyCode::Home => count,
            KeyCode::End => 0,
            KeyCode::ArrowLeft if far && after < count => count,
            KeyCode::ArrowRight if far && after > 0 => 0,
            KeyCode::ArrowLeft if after < count => after + 1,
            KeyCode::ArrowRight | KeyCode::Delete if after > 0 => {
                if key == KeyCode::Delete {
                    text.remove(caret(text, after));
                }
                after - 1
            }
            KeyCode::Delete => 0,
            _ => return false,
        };
        self.menu.caret = (self.menu.typing(), to);
        true
    }

    /// The caret is at the end of a field that was just entered, and never before its beginning.
    fn keep_caret(&mut self) {
        let after = self.menu.after();
        let count = self.field().map_or(0, |(text, ..)| text.chars().count());
        self.menu.caret = (self.menu.typing(), after.min(count));
    }
}

/// Where in the text the caret is, with so many letters behind it.
fn caret(text: &str, after: usize) -> usize {
    let Some(last) = after.checked_sub(1) else { return text.len() };
    text.char_indices().rev().nth(last).map_or(0, |(at, _)| at)
}

/// The device before or after this one. The first is the system's choice, and the
/// last, for microphones, is to do without.
fn another(devices: &[(String, String)], now: &str, or_none: bool, by: i32) -> String {
    let ids = devices.iter().map(|d| d.0.as_str());
    let all: Vec<&str> = std::iter::once("").chain(ids).chain(or_none.then_some(NO_MIC)).collect();
    let at = all.iter().position(|id| *id == now).unwrap_or(0) as i32;
    all[(at + by).rem_euclid(all.len() as i32) as usize].into()
}

/// Splits `server#CODE`, as copied from a lobby, into its server address and lobby code.
pub(super) fn parse_invite(text: &str) -> Option<(String, String)> {
    let (server, code) = text.trim().rsplit_once('#')?;
    let server = server.trim();
    if server.chars().count() > SERVER_LENGTH {
        return None;
    }
    let code = protocol::clean_code(code.trim())?;
    crate::net::known_as(server)?;
    Some((server.into(), code))
}

fn is_field(id: Id) -> bool {
    matches!(
        id,
        Id::Code | Id::Name | Id::Plate | Id::Server | Id::Host | Id::Say | Id::LobbyName | Id::Password | Id::FriendCode | Id::HexCode
    )
}

#[derive(Clone, Copy, Debug)]
struct Item {
    id: Id,
    area: Rect,
}

/// Up and down walk through the page in reading order and wrap around, which
/// works the same however the page is laid out. Tabs count as one stop, and so does a
/// part with its colors. Left and right go to the nearest item beside this one.
fn neighbor(items: &[Item], from: Id, direction: Move) -> Option<Id> {
    let at = items.iter().position(|i| i.id == from)?;
    if matches!(from, Id::Key(_) | Id::Shift | Id::Erase | Id::Done | Id::Eye | Id::Bind(..) | Id::ResetBind(_) | Id::Event(_) | Id::Recent(_) | Id::Chip(_)) && matches!(direction, Move::Up | Move::Down) {
        // From key to key by place: the nearest row, and there the nearest key.
        let here = items[at].area.center();
        let down = if direction == Move::Down { 1.0 } else { -1.0 };
        let cost = |i: &Item| {
            let away = i.area.center() - here;
            let ahead = away.y * down;
            // Past the last row it goes on at the first.
            let rows = if ahead > 1.0 { ahead } else { ahead + 10_000.0 };
            (away.y.abs() > 1.0).then_some(rows * 100.0 + away.x.abs())
        };
        let costs = items.iter().filter_map(|i| Some((cost(i)?, i.id)));
        return costs.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id)| id);
    }
    // It is beside the field, and not on the way to the next one.
    let types = items.iter().any(|i| i.id == Id::Password);
    let is_tab = |id: Id| matches!(id, Id::Tab(_) | Id::Aisle(_) | Id::Filter(_));
    let count = items.len();
    let step = match direction {
        Move::Down => 1,
        Move::Up => count - 1,
        _ => {
            let here = items[at].area;
            let side = if direction == Move::Left { -1.0 } else { 1.0 };
            let cost = |i: &Item| {
                let away = i.area.center() - here.center();
                let gap = away.y.abs() - (i.area.height() + here.height()) / 2.0;
                // Only what is really beside it, not a wider row further down.
                let beside = gap < 0.0
                    && if side > 0.0 { i.area.min.x >= here.max.x - 1.0 } else { i.area.max.x <= here.min.x + 1.0 };
                beside.then_some(away.x.abs() + away.y.abs())
            };
            return items
                .iter()
                .filter_map(|i| Some((cost(i)?, i.id)))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, id)| id);
        }
    };
    (1..count)
        .map(|n| items[(at + n * step) % count].id)
        .find(|id| !(is_tab(from) && is_tab(*id)) && !matches!(id, Id::Style(_) | Id::Tint(..)) && !(types && *id == Id::Eye))
}

/// How long somebody has to stay with a course before it is laid out behind the menus.
const SETTLED: f32 = 0.35;

/// A direction that is held on a gamepad or a wheel counts again and again, as keys do, and
/// faster after a while.
fn again(mut pressed: Vec<usize>, down: &[usize], held: &mut (Option<usize>, f32), dt: f32) -> Vec<usize> {
    let way = |b: &usize| matches!(wheel_move(*b), Some(Move::Up | Move::Down | Move::Left | Move::Right));
    if let Some(new) = pressed.iter().copied().find(way) {
        *held = (Some(new), 0.0);
        return pressed;
    }
    let Some(button) = held.0.filter(|b| down.contains(b)) else {
        *held = (None, 0.0);
        return pressed;
    };
    let turns = |t: f32| if t < 0.4 { 0 } else if t < 1.6 { 1 + ((t - 0.4) * 9.0) as u32 } else { 11 + ((t - 1.6) * 30.0) as u32 };
    let before = turns(held.1);
    held.1 += dt;
    pressed.extend((before..turns(held.1)).map(|_| button));
    pressed
}

/// Turns this frame's input into menu actions. Runs before anything that drives.
pub fn drive(
    mut ctx: Ctx,
    time: Res<Time<Real>>,
    held: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut typed: MessageReader<KeyboardInput>,
    mut wheeled: MessageReader<MouseWheel>,
    window: Query<&Window, With<PrimaryWindow>>,
    spots: Query<(&Spot, &ComputedNode, &UiGlobalTransform)>,
    letters: Query<Letters>,
    mut wheel_before: Local<Vec<usize>>,
    mut cursor_before: Local<Option<Vec2>>,
    mut idle: Local<f32>,
    mut settling: Local<(Option<MatchSetup>, f32)>,
    // The card of a meet, for how long, and whether its place is made.
    mut near: Local<(Option<sim::Road>, f32, bool)>,
    mut holding: Local<(Option<usize>, f32)>,
) {
    ctx.follow_session();
    ctx.follow_night();
    ctx.keep_today();
    if ctx.menu.eager && !ctx.boards.looking(&ctx.menu.today, &ctx.settings) {
        return ctx.start_today();
    }
    // Whoever goes back or changes something meanwhile doesn't want it any more.
    if let Some(meet) = ctx.menu.arriving.take()
        && ctx.page() == Some(Page::Setup)
        && meet == ctx.settings.solo
    {
        ctx.start();
        if ctx.menu.arriving.is_none() {
            return;
        }
    }
    let over = *ctx.screen.get() == Screen::Playing && results::is_up(&ctx.game, &ctx.session);
    if ctx.menu.finish != over {
        // Whatever had focus before the round means nothing now.
        (ctx.menu.finish, ctx.menu.focus) = (over, ctx.menu.focus.filter(|_| ctx.menu.pauses()));
    }
    let dealt = ctx.choosing().then(|| crate::net::to_wire(&ctx.chosen()).hands_out()).flatten();
    if ctx.menu.dealt != dealt {
        ctx.menu.dealt = dealt;
    }
    // A friend's invitation leads there from wherever the player is.
    if let Some(way) = ctx.friends.way() {
        match way.pass {
            Some(pass) => {
                ctx.go(Screen::Lobby);
                ctx.requests.write(Request::Invited { code: way.code, pass });
            }
            None => ctx.join(way.code, false),
        }
        return;
    }
    // Only here, never on the way to somewhere else, and not under somebody's finger.
    let calm = ctx.page() == Some(Page::Main) && ctx.menu.still > 1.5 && !ctx.menu.automated && ctx.session.status == Status::Offline;
    if calm && ctx.updates.asks(&ctx.settings) {
        ctx.open_layer(Layer::Update);
        ctx.menu.deaf = 0.8;
    }
    // Where the mouse stays for a moment is the round they mean.
    let (focus, dt) = (ctx.menu.focus, time.delta_secs());
    let rested = &mut ctx.menu.rested;
    *rested = if rested.0 == focus { (focus, rested.1 + dt) } else { (focus, 0.0) };
    if let (Some(Id::Record(_)), 0.25..) = *rested {
        ctx.menu.record = focus;
    }
    if ctx.menu.ringing > 0.0 {
        // A slow frame still lets it be heard.
        ctx.menu.ringing -= time.delta_secs().min(0.05);
    }

    // Keep the show behind the menus going.
    let finished = ctx.game.bot && ctx.game.world.phase == Phase::Done;
    *idle = if finished && ctx.menu.open { *idle + time.delta_secs() } else { 0.0 };
    // Another course or weather shows as soon as the player stops at it: laying one out takes a moment.
    let choosing = ctx.choosing();
    let chosen = ctx.chosen().tidy();
    let shown = &ctx.game.world;
    let sky = match chosen.weather {
        sim::Forecast::Clear => shown.weather == sim::Weather::Clear,
        sim::Forecast::Rain => shown.weather == sim::Weather::Rain,
        sim::Forecast::Surprise => true,
    };
    let laid = crate::scene::laid(shown, ctx.game.begins) == (chosen.road, chosen.mode, if chosen.is_on_highway() { chosen.begins } else { 0 });
    let other = choosing && (!laid || !sky);
    if settling.0 != Some(chosen) {
        *settling = (Some(chosen), 0.0);
    }
    settling.1 += time.delta_secs();
    let other = other && settling.1 > SETTLED;
    // Only one place is made at a time, and that of a meet we are in comes first.
    let arrives = ctx.session.arrives;
    let wanted = (*idle > 3.0 || other) && !arrives && *ctx.screen.get() != Screen::Playing;
    // The last one stays until this one is made.
    let ready = !wanted || laid || ctx.ahead.is_ready_from(chosen.road, chosen.mode, chosen.begins);
    if wanted && ready {
        ctx.backdrop();
    }
    ctx.menu.laying_out = choosing && !laid || arrives;
    // A meet begins the moment its card is chosen, so the place is made as soon as the player stops at it.
    let card = ctx.meet_in_focus().filter(|road| laid && !arrives && *road != chosen.road);
    if near.0 != card {
        *near = (card, 0.0, false);
    }
    near.1 += time.delta_secs();
    if let Some(road) = card
        && near.1 > SETTLED
        && !near.2
    {
        near.2 = ctx.ahead.is_ready(road, Mode::Race);
        ctx.menu.laying_out |= !near.2;
    }

    let pressed: Vec<usize> = ctx
        .controls
        .wheel
        .buttons
        .iter()
        .copied()
        .filter(|b| !wheel_before.contains(b))
        .chain(ctx.menu.fake_button.take())
        .collect();
    let pressed = again(pressed, &ctx.controls.wheel.buttons, &mut holding, time.delta_secs().min(0.05));
    wheel_before.clone_from(&ctx.controls.wheel.buttons);
    let cursor = if ctx.menu.automated {
        ctx.menu.fake_cursor
    } else {
        window.single().ok().and_then(|w| w.physical_cursor_position())
    };
    let cursor_moved = cursor != std::mem::replace(&mut *cursor_before, cursor);
    // While somebody types on the road, the keyboard is the chat's.
    if ctx.chat.busy {
        typed.clear();
    }
    let keys: Vec<KeyboardInput> =
        typed.read().filter(|k| k.state == ButtonState::Pressed).cloned().collect();

    let busy = !keys.is_empty() || !pressed.is_empty() || mouse.get_pressed().len() > 0;
    ctx.menu.still = if busy { 0.0 } else { ctx.menu.still + time.delta_secs() };
    ctx.menu.deaf -= time.delta_secs();
    let page = ctx.page();
    if let Some((_, left)) = &mut ctx.menu.copied_lobby {
        *left -= time.delta_secs();
        if *left <= 0.0 || page != Some(Page::Room) {
            ctx.menu.copied_lobby = None;
        }
    }
    if page != Some(Page::Settings) {
        // The page about buttons begins with those of whatever was used last.
        ctx.menu.device = ctx.controls.device;
        ctx.menu.news.clear();
    }
    ctx.menu.asked = keys::listen(&mut ctx, &keys, &pressed, mouse.just_pressed(MouseButton::Left), time.delta_secs().min(0.05));
    if ctx.menu.asked {
        ctx.menu.open = true;
        return;
    }
    let finish = page == Some(Page::Finish);
    ctx.menu.chooses = finish && results::is_ready(&ctx.game);
    if (page.is_none() || finish) && std::mem::take(&mut ctx.game.seen) {
        return if ctx.settings.trial.is_some() { ctx.back_to_shop() } else { ctx.go(Screen::Records) };
    }
    if page.is_none() || finish && !results::is_ready(&ctx.game) {
        // Driving, or the results are still coming in. Only one thing here belongs to the menus.
        let escape = keys.iter().any(|k| k.key_code == KeyCode::Escape && !k.repeat);
        if escape || pressed.contains(&OPTIONS_BUTTON) || pressed.contains(&pad::MENU) {
            ctx.back();
        }
    } else if page == ctx.menu.drawn && ctx.menu.deaf <= 0.0 {
        // Until a new page has been laid out there is nothing to act on.
        ctx.keep_caret();
        let area = |node: &ComputedNode, at: &UiGlobalTransform| {
            Rect::from_center_size(at.translation, node.size)
        };
        let mut items: Vec<Item> = spots
            .iter()
            .filter_map(|(spot, node, at)| match spot {
                Spot::Item(id) => Some(Item { id: *id, area: area(node, at) }),
                _ => None,
            })
            .collect();
        items.sort_by_key(|i| ctx.menu.order.iter().position(|id| *id == i.id));

        if let Some(at) = cursor {
            point(&mut ctx, &mouse, &items, &spots, at, cursor_moved, &area);
            // Clicking the label goes to the end of it.
            let boxed = |id: Id| spots.iter().any(|(spot, node, t)| *spot == Spot::Track(id) && area(node, t).contains(at));
            let field = ctx.menu.pressed.filter(|id| is_field(*id) && mouse.just_pressed(MouseButton::Left) && boxed(*id));
            if let Some(before) = field.and_then(|id| letter_at(&letters, id, at.x)) {
                let count = ctx.field().map_or(0, |(text, ..)| text.chars().count());
                ctx.menu.caret = (field, count.saturating_sub(before));
            }
        }
        let turned: f32 = wheeled.read().map(|w| w.y).sum();
        if matches!(page, Some(Page::Door | Page::Shop | Page::Records | Page::Friends | Page::Blocked)) && turned != 0.0 && !ctx.menu.automated {
            scroll(&mut ctx, if turned > 0.0 { -1 } else { 1 });
        }
        for button in pressed {
            if button == pad::X && page == Some(Page::Shop) {
                ctx.try_out();
                break;
            }
            if let Some(by) = goods::turns(button, ctx.menu.mixing.is_some()).filter(|_| page == Some(Page::Shop)) {
                ctx.turn(by);
                continue;
            }
            let Some(m) = wheel_move(button) else { continue };
            let field = ctx.menu.focus.filter(|f| m == Move::Confirm && is_field(*f));
            if let Some(field) = field {
                // There are no letters on a gamepad.
                let next = neighbor(&items, field, Move::Down).unwrap_or(field);
                // Buttons that need the text aren't there yet.
                let next = match field {
                    Id::Say => Id::Say,
                    Id::Code => Id::Join,
                    Id::FriendCode => Id::AskCode,
                    Id::Host => Id::Visit,
                    Id::Password if page != Some(Page::NewLobby) => Id::Unlock,
                    _ => next,
                };
                ctx.menu.board = Some(Board { field, next, capitals: false });
                ctx.menu.focus = None;
                break;
            }
            act(&mut ctx, &items, m);
            if ctx.page() != page {
                break;
            }
        }
        let shortcut = held.any_pressed([
            KeyCode::ControlLeft,
            KeyCode::ControlRight,
            KeyCode::AltLeft,
            KeyCode::SuperLeft,
            KeyCode::SuperRight,
        ]);
        for key in keys {
            // One key can change the page; the rest then have nothing to act on.
            if ctx.page() != page {
                break;
            }
            // Somebody may still have a foot on the gas.
            if finish && key.repeat {
                continue;
            }
            press(&mut ctx, &items, &key, shortcut);
        }
    }

    ctx.keep_wheel(time.delta_secs());
    // A plate shows on the car while it is being typed.
    if ctx.menu.typing() == Some(Id::Plate) {
        let new = Plate::new(&ctx.menu.plate);
        if ctx.settings.plate != new {
            ctx.settings.plate = new;
        }
    } else if ctx.menu.plate != ctx.settings.plate.text() {
        ctx.menu.plate = ctx.settings.plate.text();
    }

    // An emptied field goes back to its default once it is left.
    if ctx.menu.typing().is_none() && !ctx.menu.stranger && ctx.settings.player_name.trim().is_empty() {
        ctx.settings.clamp();
    }
    // A screen change only happens next frame, and it still counts as a menu.
    // At the end of a round nothing is, until somebody has left for a menu.
    ctx.menu.open = ctx.page().is_some_and(|p| p != Page::Finish) || finish && ctx.game.backdrop;
}

/// The words of a field, and how they are laid out.
type Letters = (&'static Spot, &'static Text, &'static TextLayoutInfo, &'static ComputedNode, &'static UiGlobalTransform);

/// How many letters of the field are before this place. The nearest gap between two counts.
fn letter_at(letters: &Query<Letters>, id: Id, x: f32) -> Option<usize> {
    let mut gaps = Vec::new();
    for (spot, text, laid, node, at) in letters {
        let Spot::Letters(field, first) = *spot else { continue };
        if field != id {
            continue;
        }
        let (left, count) = (at.translation.x - node.size.x / 2.0, text.0.chars().count());
        gaps.push((left + laid.size.x, first + count));
        for n in 0..count {
            let glyph = laid.glyphs.get(n).filter(|_| laid.glyphs.len() == count);
            // Where two letters are drawn as one, all count as equally wide.
            let along = glyph.map_or(laid.size.x * n as f32 / count as f32, |g| g.position.x - g.atlas_info.rect.width() / 2.0 - g.atlas_info.offset.x);
            gaps.push((left + along, first + n));
        }
    }
    gaps.into_iter().min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs())).map(|g| g.1)
}

/// The mouse: hovering focuses, clicking chooses, and sliders can be dragged.
fn point(
    ctx: &mut Ctx,
    mouse: &ButtonInput<MouseButton>,
    items: &[Item],
    spots: &Query<(&Spot, &ComputedNode, &UiGlobalTransform)>,
    at: Vec2,
    moved: bool,
    area: &impl Fn(&ComputedNode, &UiGlobalTransform) -> Rect,
) {
    let over = items.iter().find(|i| i.area.contains(at)).map(|i| i.id);
    let clicked = mouse.just_pressed(MouseButton::Left);
    // A nudge of the mouse doesn't take the keyboard from somebody who types.
    let moved = moved && ctx.menu.typing().is_none();
    if ctx.menu.pressed.is_none() && (moved || clicked) {
        if let Some(id) = over {
            // On the way to "Drive this" the mouse crosses other rounds. See `rest`.
            let picked = ctx.menu.record;
            ctx.focus(id);
            if !clicked {
                ctx.menu.record = picked;
            }
        }
    }
    if clicked {
        ctx.menu.pressed = over;
    }
    let Some(id) = ctx.menu.pressed else { return };
    if let Id::Rim | Id::Strength | Id::Bright = id {
        let track = spots.iter().find(|(spot, ..)| **spot == Spot::Track(id)).map(|(_, node, t)| area(node, t));
        if let Some(track) = track.filter(|t| (clicked || moved) && t.width() > 0.0) {
            ctx.drag_color(id, track, at, clicked);
        }
    }
    if let Id::Knob(knob) = id {
        let track = spots.iter().find(|(spot, ..)| **spot == Spot::Track(id));
        if let Some(track) = track.map(|(_, node, t)| area(node, t)).filter(|t| t.width() > 0.0) {
            // Clicking the label only gives it focus.
            let grab = clicked && track.inflate(12.0).contains(at);
            let dragging = !clicked && moved && at.x > track.min.x - 200.0;
            if grab || dragging {
                let (low, high, ..) = knob.range();
                let share = ((at.x - track.min.x) / track.width()).clamp(0.0, 1.0);
                let value = low + share * (high - low);
                knob.put(&mut ctx.settings, value);
            }
        }
    }
    if mouse.just_released(MouseButton::Left) {
        ctx.menu.pressed = None;
        if over == Some(id) {
            let arrow = spots.iter().find_map(|(spot, node, t)| match spot {
                Spot::Arrow(_, by) if area(node, t).contains(at) => Some(*by),
                _ => None,
            });
            match arrow {
                Some(by) => drop(ctx.step(id, by)),
                None if is_field(id) => {}
                None => ctx.confirm(id),
            }
        }
    } else if !mouse.pressed(MouseButton::Left) {
        ctx.menu.pressed = None;
    }
}

fn press(ctx: &mut Ctx, items: &[Item], key: &KeyboardInput, shortcut: bool) {
    if ctx.menu.typing().is_some() {
        if key.key_code == KeyCode::Backspace {
            if !shortcut {
                ctx.erase();
            } else if let Some((text, ..)) = ctx.field() {
                text.clear();
                ctx.keep_caret();
            }
            return;
        }
        if ctx.edit(key.key_code, shortcut) {
            return;
        }
        if shortcut && key.key_code == KeyCode::KeyV && !key.repeat {
            return ctx.paste();
        }
        let new = key.text.as_deref().filter(|t| !shortcut && !t.chars().any(char::is_control));
        if let Some(new) = new {
            new.chars().for_each(|c| ctx.enter(c));
            return;
        }
    }
    let m = match key.key_code {
        KeyCode::KeyT if !key.repeat && !shortcut && items.iter().any(|i| i.id == Id::Say) => {
            return ctx.focus(Id::Say);
        }
        KeyCode::KeyT if !key.repeat && !shortcut && ctx.page() == Some(Page::Shop) => return ctx.try_out(),
        KeyCode::KeyQ if !shortcut && ctx.page() == Some(Page::Shop) => return ctx.turn(-1),
        KeyCode::KeyE if !shortcut && ctx.page() == Some(Page::Shop) => return ctx.turn(1),
        KeyCode::ArrowUp | KeyCode::KeyW => Move::Up,
        KeyCode::ArrowDown | KeyCode::KeyS => Move::Down,
        KeyCode::ArrowLeft | KeyCode::KeyA => Move::Left,
        KeyCode::ArrowRight | KeyCode::KeyD => Move::Right,
        KeyCode::Tab => Move::Down,
        KeyCode::Enter | KeyCode::NumpadEnter if !key.repeat && !shortcut => Move::Confirm,
        KeyCode::Escape if !key.repeat => Move::Back,
        _ => return,
    };
    act(ctx, items, m);
}

fn act(ctx: &mut Ctx, items: &[Item], m: Move) {
    let Some(focus) = ctx.menu.focus else { return };
    let unlocks = focus == Id::Password && matches!(ctx.page(), Some(Page::Locked | Page::Door));
    if let (Id::Lobby(_) | Id::Record(_) | Id::Pal(_) | Id::Goods(_) | Id::Bike(_), Move::Up | Move::Down) = (focus, m) {
        // Also to those that are out of view. The page follows.
        let (mut all, _) = list(ctx.page(), &ctx.menu, &ctx.session, &ctx.boards, &ctx.friends);
        // Headings are only to be read.
        all.retain(|id| id.is_some() || !matches!(focus, Id::Goods(_) | Id::Bike(_)));
        let to = all.iter().position(|id| *id == Some(focus)).and_then(|at| {
            let to = if m == Move::Up { at.checked_sub(1)? } else { at + 1 };
            *all.get(to)?
        });
        if let Some(to) = to {
            return ctx.focus(to);
        }
    }
    match m {
        Move::Back => ctx.back(),
        // Enter in a field moves on, except that a lobby code is ready to use.
        Move::Confirm if focus == Id::Say && protocol::clean_say(&ctx.chat.text).is_none() => {}
        Move::Confirm if is_field(focus) && !matches!(focus, Id::Code | Id::Say | Id::FriendCode | Id::Host) && !unlocks => {
            act(ctx, items, Move::Down);
        }
        Move::Confirm => ctx.confirm(focus),
        Move::Left | Move::Right if ctx.step(focus, if m == Move::Left { -1 } else { 1 }) => {}
        _ => {
            let Some(mut to) = neighbor(items, focus, m) else { return };
            // Tabs open as you move along them. Coming back up lands on the open one.
            if let Id::Tab(tab) = to {
                if matches!(focus, Id::Tab(_)) {
                    ctx.menu.tab = tab;
                } else {
                    to = Id::Tab(ctx.menu.tab);
                }
            }
            match (focus, to) {
                (Id::Aisle(_), Id::Aisle(aisle)) => ctx.open_aisle(aisle),
                (Id::Filter(_), Id::Filter(filter)) => ctx.set_filter(filter),
                (Id::Aisle(_), Id::Filter(_)) => to = Id::Filter(ctx.menu.filter),
                (_, Id::Aisle(_) | Id::Filter(_)) => to = Id::Aisle(ctx.menu.aisle),
                _ => {}
            }
            ctx.focus(to);
        }
    }
}

impl Menu {
    /// There is a chat on the page that shows.
    pub fn shows_chat(&self, screen: Screen, status: Status) -> bool {
        matches!(self.page(screen, status), Some(Page::Room | Page::Results | Page::Between))
    }
}

/// The mouse wheel moves the list.
fn scroll(ctx: &mut Ctx, by: isize) {
    let (all, fit) = list(ctx.page(), &ctx.menu, &ctx.session, &ctx.boards, &ctx.friends);
    let last = all.len().saturating_sub(fit);
    let first = ctx.menu.scroll.saturating_add_signed(by).min(last);
    // The focus stays in view, or the page would jump back to it.
    let at = all.iter().position(|id| id.is_some() && *id == ctx.menu.focus);
    if let Some(at) = at {
        // The nearest one, and never a heading.
        let view = first..(first + fit).min(all.len());
        let to = view.filter(|i| all[*i].is_some()).min_by_key(|i| i.abs_diff(at));
        if let Some(id) = to.and_then(|i| all[i]) {
            ctx.focus(id);
        }
    }
    ctx.menu.scroll = first;
}

// ---------------------------------------------------------------- Drawing

/// Rebuilds the page if anything about it changed.
pub fn draw(
    mut commands: Commands,
    mut menu: ResMut<Menu>,
    settings: Res<Settings>,
    session: Res<Session>,
    (chat, boards, friends, updates, game): (Res<Chat>, Res<Boards>, Res<Friends>, Res<Updates>, Res<Game>),
    (voice, laps): (Res<Voice>, Res<crate::dirt::Laps>),
    (controls, labels): (Res<Controls>, Res<Labels>),
    screen: Res<State<Screen>>,
    (fonts, scale): (Res<Fonts>, Res<UiScale>),
    (kids, mut texts): (Query<&Children>, Query<&mut Text>),
    mut shown: Local<Option<(El, Entity, f32)>>,
) {
    let page = menu.page(*screen.get(), session.status);
    let Some(page) = page else {
        if let Some((_, root, _)) = shown.take() {
            commands.entity(root).despawn();
        }
        (menu.drawn, menu.shows) = (None, Shows::default());
        return;
    };
    // The other rows of that page leave the picture as it is.
    if let Some(topic) = menu.focus.and_then(Topic::of).filter(|t| *t != menu.topic) {
        menu.topic = topic;
    }
    let (all, fit) = list(Some(page), &menu, &session, &boards, &friends);
    menu.scroll = menu.scroll.min(all.len().saturating_sub(fit));
    if let Some(at) = all.iter().position(|id| id.is_some() && *id == menu.focus) {
        // With the heading right above it.
        let top = if page == Page::Shop && at > 0 && all[at - 1].is_none() { at - 1 } else { at };
        menu.scroll = menu.scroll.clamp((at + 1).saturating_sub(fit), top);
    }
    let names = Names::new(&controls, &settings, &labels);
    let sheet = (page == Page::Finish).then(|| results::sheet(&game, &settings, Some(&boards), &laps, names, false)).flatten();
    let run = (page == Page::Finish).then(|| highway::report(&game, &session, &settings, &boards, names)).flatten();
    let build = |menu: &Menu| {
        pages::build(&View {
            page,
            menu,
            settings: &settings,
            session: &session,
            boards: &boards,
            friends: &friends,
            updates: &updates,
            watching: game.is_watching(),
            meets: game.world.is_meet(),
            rides: game.world.car.kind.is_bike() && game.world.phase != sim::Phase::Done && !game.backdrop && !game.is_watching(),
            keeps: if game.world.is_meet() { crate::keeps_car(&game.world) } else { None },
            sheet: sheet.as_ref(),
            run: run.as_ref(),
            draft: &chat.text,
            read: chat.end(&session.chat),
            voice: &voice,
            wheel: &controls.wheel,
            pad: controls.pad.name.as_deref(),
            names,
        })
    };
    let mut el = build(&menu);
    // Focus always rests on something that is on the page and can be chosen.
    let mut items = Vec::new();
    el.items(&mut items);
    if menu.focus.is_none_or(|f| !items.contains(&f)) {
        let first = page.first_focus(&menu, &items);
        menu.focus = items.iter().find(|i| **i == first).or(items.first()).copied();
        el = build(&menu);
    }
    menu.order = items;
    menu.drawn = Some(page);
    menu.shows = Shows { film: el.any(|e| e.film), car: el.any(|e| e.car) };
    // Small letters stay readable in a small window, as far as there is room for them.
    let least = (13.5 / scale.0).min(18.0);
    if shown.as_ref().is_some_and(|(old, _, size)| *old == el && *size == least) {
        return;
    }
    // Another second on a clock doesn't need the page to be built again.
    if let Some((old, root, size)) = &mut *shown
        && *size == least
        && el.is_like(old)
        && el.rewrite(old, *root, &kids, &mut texts)
    {
        *old = el;
        return;
    }
    if let Some((_, old, _)) = shown.take() {
        commands.entity(old).despawn();
    }
    let root = el.spawn(&mut commands, &fonts, None, least);
    *shown = Some((el, root, least));
}

/// Moves the live input display and blinks the text cursor.
fn live(
    (controls, menu): (Res<Controls>, Res<Menu>),
    (settings, labels): (Res<Settings>, Res<Labels>),
    voice: Res<Voice>,
    time: Res<Time<Real>>,
    mut parts: Query<(&Spot, &mut Node, Option<&mut Text>)>,
) {
    let raw = &controls.raw;
    // Any change makes the whole page get laid out again, so only steps that can be seen.
    let share = |v: f32| percent((v * 250.0).round() * 0.4);
    for (spot, mut node, text) in &mut parts {
        let Spot::Live(part) = spot else { continue };
        match part {
            Live::Steer => {
                let left = share(0.5 + raw.steer * 0.5);
                if node.left != left {
                    node.left = left;
                }
            }
            Live::Gas | Live::Brake | Live::Voice => {
                let width = share(match part {
                    Live::Gas => raw.throttle,
                    Live::Brake => raw.brake,
                    _ => voice.level(),
                });
                if node.width != width {
                    node.width = width;
                }
            }
            Live::Caret => {
                // It shows while it moves.
                let on = time.elapsed_secs().fract() < 0.6 || menu.still < 0.4;
                let height = px(if on { 28 } else { 0 });
                if node.height != height {
                    node.height = height;
                }
            }
            Live::Buttons => {
                let mut all: Vec<String> = Vec::new();
                all.extend(raw.boost.then(|| "boost".into()));
                all.extend(raw.lob.then(|| "lob".into()));
                let names = Names::new(&controls, &settings, &labels);
                // The sticks also count as buttons, for the menus.
                let buttons = controls.wheel.buttons.iter().filter(|b| **b < pad::STICK_UP);
                all.extend(buttons.map(|b| names.press(controls.device, Press::Button(*b))));
                let none = if all.is_empty() { "none" } else { "" };
                let new = format!("Pressed: {none}{}", all.join(", "));
                if let Some(mut text) = text.filter(|t| t.0 != new) {
                    text.0 = new;
                }
            }
        }
    }
}

// ----------------------------------------------------------------- Window

/// Everything is laid out for 1600x900 and scaled to fit. Wider or taller
/// windows show more of the road, never less of the menu.
fn fit(window: Query<&Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    let Ok(window) = window.single() else { return };
    let new = (window.width() / 1600.0).min(window.height() / 900.0).max(0.3);
    if window.height() > 0.0 && (scale.0 - new).abs() > 1e-3 {
        scale.0 = new;
    }
}

pub fn window_mode(settings: &Settings) -> WindowMode {
    if settings.fullscreen {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    }
}

pub fn present_mode(settings: &Settings) -> PresentMode {
    if settings.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync }
}

fn video(settings: Res<Settings>, mut window: Query<&mut Window, With<PrimaryWindow>>) {
    if !settings.is_changed() {
        return;
    }
    let Ok(mut window) = window.single_mut() else { return };
    if window.mode != window_mode(&settings) {
        window.mode = window_mode(&settings);
    }
    if window.present_mode != present_mode(&settings) {
        window.present_mode = present_mode(&settings);
    }
}
