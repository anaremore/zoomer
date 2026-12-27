//! Waving, dancing and the like, whenever a player feels like it: the wheel of eight to choose
//! from, who shows what at the moment, and the pictures over the others' cars.
//!
//! One button does it all. Held, it opens the wheel, and letting go uses what was chosen. A
//! short tap does the last one again, or ends a dance. All of it is only for show: the rules
//! know nothing of it. The poses are in `people::gestures` and `people::moves`.

pub mod cars;
mod overclock;
mod pictures;
mod rehearsal;

use bevy::{input::mouse::AccumulatedMouseMotion, prelude::*, text::FontSize};
use protocol::{Emote, LOUDSPEAKER};
use sim::Walker;

use crate::{
    Game,
    audio::UiSound,
    binds::Action,
    clips::Told,
    epic::Groove,
    hud::{ACCENT, CREAM, DIM, PANEL},
    input::{self, Controls, Device},
    net::{Request, Session, Status},
    people::{Slot, gestures::Gesture, seat},
    scene::Draw,
    settings::{Screen, Settings},
    shop,
    voice::{self, Voice},
};
use cars::Trick;
pub use pictures::Pictures;

/// Places on the wheel, from the top and clockwise.
pub const PLACES: usize = 8;
/// Beats for which somebody dances in their seat. On foot they go on until something ends it.
const SEATED: f32 = 20.0;
/// Seconds between two of your own, a little more than the server wants.
const EVERY: f32 = 0.8;
/// Whoever moves sooner than this was still coming to a stop.
const GRACE: f32 = 0.8;
/// How fast that is, in m/s.
const STILL: f32 = 0.5;

pub fn plugin(app: &mut App) {
    app.init_resource::<Emotes>()
        .init_resource::<Picker>()
        .init_resource::<Pictures>()
        .add_systems(Startup, setup)
        // The button is read before, and the view moves after it.
        .add_systems(Update, (pick.after(input::read).before(input::look_around), run.after(pick).before(Draw).before(crate::clips::begin)))
        .add_systems(Update, (wheel, signs).after(Draw).in_set(Told));
    cars::plugin(app);
    overclock::plugin(app);
    rehearsal::plugin(app);
}

// ---------------------------------------------------------------- Choices

/// What can be in a place on the wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Gesture(Gesture),
    /// Whatever dance the player wears.
    Mine,
    /// One of those they own.
    Dance(u8),
    /// Something the car can do. It gets onto the wheel by itself.
    Car(Trick),
}

/// What the wheel holds as long as nobody has changed it.
pub const USUAL: [Choice; PLACES] = [
    Choice::Mine,
    Choice::Gesture(Gesture::Wave),
    Choice::Gesture(Gesture::ThumbsUp),
    Choice::Gesture(Gesture::Clap),
    Choice::Gesture(Gesture::Laugh),
    Choice::Gesture(Gesture::Point),
    Choice::Gesture(Gesture::Facepalm),
    Choice::Gesture(Gesture::Shrug),
];

fn owns(settings: &Settings, dance: u8) -> bool {
    usize::from(dance) < Slot::Celebration.parts().len()
        && shop::sells(Slot::Celebration, dance).is_none_or(|item| settings.has(item))
}

impl Choice {
    /// All that this player has to choose from.
    pub fn all(settings: &Settings) -> Vec<Choice> {
        let dances = (0..protocol::DANCES).filter(|d| owns(settings, *d)).map(Choice::Dance);
        [Choice::Mine].into_iter().chain(Gesture::ALL.map(Choice::Gesture)).chain(dances).collect()
    }

    /// What it means for them right now. A dance they don't have is the one they wear.
    pub fn emote(self, settings: &Settings) -> Emote {
        match self {
            Choice::Gesture(g) => Emote::Gesture(g as u8),
            Choice::Car(t) => Emote::Car(t as u8),
            Choice::Dance(d) if owns(settings, d) => Emote::Dance(d),
            _ => Emote::Dance(settings.driver.pick(Slot::Celebration).part),
        }
    }

    pub fn name(self, settings: &Settings) -> &'static str {
        match self {
            Choice::Mine => "My dance",
            Choice::Gesture(g) => g.name(),
            Choice::Car(t) => t.name(),
            Choice::Dance(d) if owns(settings, d) => Slot::Celebration.parts()[usize::from(d)].name,
            Choice::Dance(_) => "My dance",
        }
    }

    fn to_text(self) -> String {
        match self {
            Choice::Mine => "mine".into(),
            Choice::Gesture(g) => g.key().into(),
            Choice::Car(t) => t.key().into(),
            Choice::Dance(d) => format!("dance:{}", Slot::Celebration.parts().get(usize::from(d)).map_or("", |p| p.key)),
        }
    }

    pub fn from_text(text: &str) -> Option<Self> {
        if let Some(key) = text.strip_prefix("dance:") {
            return Slot::Celebration.parts().iter().position(|p| p.key == key).map(|i| Choice::Dance(i as u8));
        }
        if let Some(trick) = Trick::ALL.iter().copied().find(|t| t.key() == text) {
            return Some(Choice::Car(trick));
        }
        if text == "mine" {
            return Some(Choice::Mine);
        }
        Gesture::ALL.into_iter().find(|g| g.key() == text).map(Choice::Gesture)
    }
}

pub fn to_text(places: &[Choice; PLACES]) -> String {
    places.map(Choice::to_text).join(" ")
}

/// A place that can't be read holds what it usually does.
pub fn from_text(text: &str) -> [Choice; PLACES] {
    let mut words = text.split_whitespace();
    USUAL.map(|usual| words.next().and_then(Choice::from_text).unwrap_or(usual))
}

// ----------------------------------------------------------- Who does what

/// Somebody is at it.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub emote: Emote,
    /// Seconds since it began.
    age: f32,
    /// The beat on which it began, and how far into it they are: half a second for each beat.
    start: f32,
    t: f32,
    walks: bool,
}

impl Shown {
    pub fn new(emote: Emote, groove: &Groove, walks: bool) -> Self {
        Self { emote, age: 0.0, start: groove.beat.round(), t: 0.0, walks }
    }

    /// For the poses.
    pub fn time(&self) -> f32 {
        self.t
    }

    pub fn gesture(&self) -> Option<Gesture> {
        if let Emote::Gesture(i) = self.emote { Gesture::ALL.get(usize::from(i)).copied() } else { None }
    }

    /// What their car does.
    pub fn trick(&self) -> Option<Trick> {
        Trick::of(self.emote)
    }

    /// At the wheel of a car.
    pub fn act(&self) -> (seat::Act, f32) {
        (self.gesture().map_or(seat::Act::Groove, seat::Act::Gesture), self.t)
    }

    /// Goes on for one frame. False once it is over.
    fn go_on(&mut self, dt: f32, groove: &Groove, foot: Option<&Walker>, rides: bool) -> bool {
        self.age += dt;
        // In time with the music that is heard here, which may have changed to another piece.
        if groove.beat < self.start - 1.0 {
            self.start = groove.beat.round();
        }
        self.t = if self.gesture().is_some() || self.trick().is_some() { self.age } else { ((groove.beat - self.start) * 0.5).max(0.0) };
        if self.age < GRACE {
            self.walks = foot.is_some();
        }
        if self.walks != foot.is_some() || foot.is_some_and(|f| f.act != sim::Act::Free) {
            return false;
        }
        if let Some(trick) = self.trick() {
            return foot.is_none() && self.age < trick.length();
        }
        match (self.gesture(), foot) {
            (Some(gesture), _) => self.age < gesture.length(),
            (None, Some(walker)) if !rides => self.age < GRACE || walker.pace() < STILL,
            (None, _) => self.t * 2.0 < SEATED,
        }
    }
}

#[derive(Resource, Clone, Default)]
pub struct Emotes {
    pub me: Option<Shown>,
    others: Vec<(u8, Shown)>,
    last: Option<Choice>,
    /// Seconds until the next one of our own.
    wait: f32,
    /// The match and the hole that all of it belongs to.
    round: (u64, usize, u32),
}

impl Emotes {
    /// Whether one of the others dances.
    pub fn is_party(&self) -> bool {
        self.others.iter().any(|(_, shown)| matches!(shown.emote, Emote::Dance(_)))
    }

    pub fn other(&self, id: u8) -> Option<&Shown> {
        self.others.iter().find(|o| o.0 == id).map(|o| &o.1)
    }

    /// Whether we talk through the horns on the roof.
    pub fn is_loud(&self) -> bool {
        self.me.is_some_and(|s| s.emote == LOUDSPEAKER)
    }

    /// What to draw over somebody's car. A dance is seen soon enough, so only at first. A loudspeaker says who talks.
    pub fn picture(&self, id: u8) -> Option<Emote> {
        self.other(id).filter(|s| s.age < 5.0 || s.emote == LOUDSPEAKER).map(|s| s.emote)
    }
}

/// Our own, on this screen and on all the others.
pub fn start(emotes: &mut Emotes, emote: Emote, game: &Game, groove: &Groove, online: bool, requests: &mut MessageWriter<Request>) -> bool {
    let foot = game.world.foot.as_ref();
    if emotes.wait > 0.0 || foot.is_some_and(|f| f.act != sim::Act::Free) {
        return false;
    }
    emotes.wait = EVERY;
    // Once more turns it off.
    if emote == LOUDSPEAKER && emotes.is_loud() {
        emotes.me = None;
        if online {
            requests.write(Request::Emote(None));
        }
        return false;
    }
    emotes.me = Some(Shown::new(emote, groove, foot.is_some()));
    if online {
        requests.write(Request::Emote(Some(emote)));
    }
    true
}

fn run(
    (time, groove): (Res<Time<Real>>, Res<Groove>),
    game: Res<Game>,
    mut session: ResMut<Session>,
    mut emotes: ResMut<Emotes>,
    mut requests: MessageWriter<Request>,
) {
    let w = &game.world;
    let online = session.status == Status::Playing;
    let match_ = session.room.as_ref().map_or(0, |r| r.setup.seed);
    // The clock only ever goes back for a new round.
    let round = (match_, w.putt.map_or(0, |p| p.hole), w.tick);
    let same = (round.0, round.1) == (emotes.round.0, emotes.round.1) && round.2 + 120 >= emotes.round.2;
    if !same || !online && !emotes.others.is_empty() {
        (emotes.me, emotes.others) = (None, Vec::new());
    }
    emotes.round = round;
    // At the end of Party Night they are seen on the podium: see there.
    let ceremony = session.status == Status::Results && session.card.as_ref().is_some_and(|c| c.is_ceremony());
    if !session.emoted.is_empty() && !ceremony {
        for (id, emote) in std::mem::take(&mut session.emoted) {
            emotes.others.retain(|o| o.0 != id);
            let there = session.remotes.iter().find(|r| r.id == id).filter(|_| online);
            if let (Some(emote), Some(r)) = (emote, there) {
                emotes.others.push((id, Shown::new(emote, &groove, r.foot.is_some())));
            }
        }
    }
    if game.paused {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    emotes.wait = (emotes.wait - dt).max(0.0);
    let rides = |life: sim::Life| matches!(life, sim::Life::Ghost { on: Some(_), .. });
    if let Some(me) = &mut emotes.me
        && !me.go_on(dt, &groove, w.foot.as_ref(), rides(w.life))
    {
        // The others would notice as well, but only once they see us walk.
        if (me.gesture().is_none() && me.walks || me.emote == LOUDSPEAKER) && online {
            requests.write(Request::Emote(None));
        }
        emotes.me = None;
    }
    if !emotes.others.is_empty() {
        emotes.others.retain_mut(|(id, shown)| {
            let r = session.remotes.iter().find(|r| r.id == *id);
            r.is_some_and(|r| shown.go_on(dt, &groove, r.foot.as_ref(), rides(r.life)))
        });
    }
}

// ----------------------------------------------------------------- Picking

/// Seconds after which a button that is held is no longer a tap, and the wheel comes up.
const TAP: f32 = 0.22;
/// Seconds for which the choice stays after the stick has sprung back.
const KEPT: f32 = 0.25;
/// How far the mouse has to go for a choice, and how far back it counts.
const FLICK: (f32, f32) = (24.0, 70.0);

#[derive(Resource, Default)]
pub struct Picker {
    /// How long the button has been held.
    held: Option<f32>,
    open: bool,
    choice: Option<usize>,
    /// Seconds left of a choice that nothing points at any more.
    kept: f32,
    aim: Vec2,
    /// Which directions of the D-pad were down before.
    ways: [bool; 4],
    /// Used already, by its number.
    used: bool,
    /// What was used last, and for how much longer it is shown.
    done: Option<(Emote, f32)>,
}

impl Picker {
    pub fn is_open(&self) -> bool {
        self.open && !self.used
    }
}

/// The place that lies this way, with y down as mice and sticks have it.
fn place_of(way: Vec2) -> usize {
    let turn = way.x.atan2(-way.y) / std::f32::consts::TAU;
    (turn * PLACES as f32).round().rem_euclid(PLACES as f32) as usize % PLACES
}

fn pick(
    (time, groove): (Res<Time<Real>>, Res<Groove>),
    (keys, mouse): (Res<ButtonInput<KeyCode>>, Res<AccumulatedMouseMotion>),
    (game, session, settings): (Res<Game>, Res<Session>, Res<Settings>),
    mut c: ResMut<Controls>,
    mut picker: ResMut<Picker>,
    mut emotes: ResMut<Emotes>,
    mut requests: MessageWriter<Request>,
    mut sounds: MessageWriter<UiSound>,
) {
    let (p, dt) = (&mut *picker, time.delta_secs().min(0.1));
    p.done = p.done.map(|(e, left)| (e, left - dt)).filter(|d| d.1 > 0.0);
    let online = session.status == Status::Playing;
    if game.hands_off {
        (p.held, p.open, c.picking) = (None, false, false);
        return;
    }
    let ways: [bool; 4] = std::array::from_fn(|i| c.wheel.buttons.contains(&(wheel::D_PAD + i)));
    if c.newly(Action::Emote) && p.held.is_none() {
        // Whatever is down already was meant for something else.
        *p = Picker { held: Some(0.0), done: p.done, ways, ..default() };
    }
    let Some(held) = p.held else {
        c.picking = false;
        return;
    };
    let places = cars::places(&settings, &game);
    // The same button may be the one to talk with. Then only the stick opens the wheel.
    let talks = c.holds(Action::Talk) && voice::pushes(&settings, &session);
    let mut use_it = |emote: Emote, p: &mut Picker, emotes: &mut Emotes| {
        if start(emotes, emote, &game, &groove, online, &mut requests) {
            p.done = Some((emote, 1.4));
        }
    };
    if !c.holds(Action::Emote) {
        if let Some(place) = p.choice.filter(|_| !p.used) {
            let choice = places[place];
            emotes.last = Some(choice);
            use_it(choice.emote(&settings), p, &mut emotes);
        } else if held < TAP && !p.used && !talks {
            if emotes.me.is_some_and(|m| matches!(m.emote, Emote::Dance(_))) {
                emotes.me = None;
                if online {
                    requests.write(Request::Emote(None));
                }
            } else {
                // In another car, or on foot, there may be no such thing.
                let last = emotes.last.filter(|l| !matches!(l, Choice::Car(_)) || places.contains(l)).unwrap_or(places[1]);
                use_it(last.emote(&settings), p, &mut emotes);
            }
        }
        (p.held, p.open, c.picking) = (None, false, false);
        return;
    }
    p.held = Some(held + dt);
    let before = p.choice;
    // A number is quickest of all.
    use KeyCode::*;
    const NUMBERS: [[KeyCode; 2]; PLACES] = [
        [Digit1, Numpad1],
        [Digit2, Numpad2],
        [Digit3, Numpad3],
        [Digit4, Numpad4],
        [Digit5, Numpad5],
        [Digit6, Numpad6],
        [Digit7, Numpad7],
        [Digit8, Numpad8],
    ];
    if let Some(place) = NUMBERS.iter().position(|k| keys.any_just_pressed(*k)).filter(|_| held > 0.0) {
        let choice = places[place];
        (p.used, p.choice, emotes.last) = (true, None, Some(choice));
        use_it(choice.emote(&settings), p, &mut emotes);
    }
    let [right, down] = input::looking(&c.pad, &settings);
    let stick = Vec2::new(right, down);
    if !c.is_unattended() {
        p.aim = (p.aim + mouse.delta).clamp_length_max(FLICK.1);
    }
    p.kept = (p.kept - dt).max(0.0);
    if stick.length() > 0.6 {
        (p.choice, p.kept, p.aim) = (Some(place_of(stick)), KEPT, Vec2::ZERO);
    } else if (0..4).any(|i| ways[i] && !p.ways[i]) {
        // Two of them at once are a corner. Letting go of one doesn't change that.
        let on = |i: usize| f32::from(ways[i]);
        let way = Vec2::new(on(1) - on(3), on(2) - on(0));
        if way != Vec2::ZERO {
            (p.choice, p.kept) = (Some(place_of(way)), f32::MAX);
        }
    } else if mouse.delta != Vec2::ZERO && p.aim.length() > FLICK.0 {
        (p.choice, p.kept) = (Some(place_of(p.aim)), f32::MAX);
    } else if mouse.delta != Vec2::ZERO && p.aim.length() < FLICK.0 / 2.0 {
        // Back in the middle.
        p.choice = None;
    } else if p.kept <= 0.0 {
        p.choice = None;
    }
    p.ways = ways;
    p.open |= p.choice.is_some() || p.held.is_some_and(|h| h >= TAP) && !talks;
    // Before that, the stick and the D-pad still move the view.
    c.picking = !talks || p.open;
    if p.choice.is_some() && p.choice != before {
        sounds.write(UiSound::Move);
    }
}

// ---------------------------------------------------------------- On screen

/// All of it, in the corner where nothing else is: not on the road and not on the ball.
#[derive(Component)]
struct Wheel;
#[derive(Component)]
struct Place(usize);
#[derive(Component)]
struct PlacePicture(usize);
#[derive(Component)]
struct PlaceNumber;
#[derive(Component)]
struct Chosen;
/// What has just been used, for those who can't see themselves.
#[derive(Component)]
struct Done;
#[derive(Component)]
struct DonePicture;

/// Over the name of another player.
#[derive(Component)]
pub struct Sign(pub usize);
#[derive(Component)]
struct SignPicture(usize);

const WIDTH: f32 = 316.0;
const CELL: f32 = 82.0;

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    let bold: Handle<Font> = assets.load("embedded://zoomer/fonts/Kanit-BoldItalic.ttf");
    let medium: Handle<Font> = assets.load("embedded://zoomer/fonts/Kanit-MediumItalic.ttf");
    let place = |at: Vec2, size: f32| Node {
        position_type: PositionType::Absolute,
        left: px(at.x - size / 2.0),
        top: px(at.y - size / 2.0),
        width: px(size),
        height: px(size),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border: UiRect::all(px(3)),
        border_radius: BorderRadius::MAX,
        ..default()
    };
    let corner = Node { position_type: PositionType::Absolute, left: px(28), bottom: px(28), width: px(WIDTH), height: px(WIDTH), ..default() };
    let middle = Vec2::splat(WIDTH / 2.0);
    let font = |font: &Handle<Font>, size: f32| TextFont { font: font.clone().into(), font_size: FontSize::Px(size), ..default() };
    commands.spawn((Wheel, corner.clone(), GlobalZIndex(3), Visibility::Hidden)).with_children(|all| {
        // Keeps the road from showing through in between.
        all.spawn((Node { border: default(), ..place(middle, WIDTH + 12.0) }, BackgroundColor(PANEL.with_alpha(0.55))));
        for i in 0..PLACES {
            let (sin, cos) = (i as f32 / PLACES as f32 * std::f32::consts::TAU).sin_cos();
            let at = middle + Vec2::new(sin, -cos) * (WIDTH - CELL) / 2.0;
            all.spawn((Place(i), place(at, CELL), BackgroundColor(PANEL), BorderColor::all(Color::NONE))).with_children(|cell| {
                cell.spawn((PlacePicture(i), Node { width: px(62), height: px(62), ..default() }, ImageNode::default()));
                cell.spawn((
                    PlaceNumber,
                    Text::new((i + 1).to_string()),
                    font(&medium, 17.0),
                    TextColor(CREAM),
                    TextShadow { offset: Vec2::splat(1.5), color: Color::srgb(0.14, 0.11, 0.23) },
                    Node { position_type: PositionType::Absolute, right: px(-2), bottom: px(-6), ..default() },
                ));
            });
        }
        let label = Node { width: px(120), padding: UiRect::axes(px(4), px(4)), justify_content: JustifyContent::Center, ..place(middle, 0.0) };
        all.spawn(Node { left: px(middle.x - 63.0), top: px(middle.y - 40.0), height: px(80), border_radius: default(), border: default(), ..label }).with_child((
            Chosen,
            Text::new(""),
            font(&bold, 22.0),
            TextColor(CREAM),
            TextLayout::justify(Justify::Center),
            TextShadow { offset: Vec2::splat(2.0), color: Color::srgb(0.14, 0.11, 0.23) },
        ));
    });
    commands.spawn((Done, corner, Visibility::Hidden)).with_children(|all| {
        let node = Node { left: px(0), top: auto(), bottom: px(0), ..place(Vec2::ZERO, 104.0) };
        all.spawn((node, BackgroundColor(PANEL), BorderColor::all(ACCENT)))
            .with_child((DonePicture, Node { width: px(80), height: px(80), ..default() }, ImageNode::default()));
    });
}

/// The picture that a name tag shows, for `net::view`.
pub fn sign(i: usize) -> impl Bundle {
    let node = |size: f32, display: Display| Node {
        width: px(size),
        height: px(size),
        display,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border_radius: BorderRadius::MAX,
        flex_shrink: 0.0,
        ..default()
    };
    (
        Sign(i),
        Node { border: UiRect::all(px(4)), ..node(92.0, Display::None) },
        BackgroundColor(PANEL),
        BorderColor::all(ACCENT),
        children![(SignPicture(i), node(74.0, Display::Flex), ImageNode::default())],
    )
}

fn show(visible: &mut Mut<Visibility>, on: bool) {
    visible.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
}

fn wheel(
    (picker, emotes, pictures, settings, controls, game): (Res<Picker>, Res<Emotes>, Res<Pictures>, Res<Settings>, Res<Controls>, Res<Game>),
    screen: Res<State<Screen>>,
    mut wheel: Single<&mut Visibility, (With<Wheel>, Without<Done>, Without<PlaceNumber>)>,
    mut done: Single<&mut Visibility, (With<Done>, Without<PlaceNumber>)>,
    mut done_picture: Single<&mut ImageNode, (With<DonePicture>, Without<PlacePicture>)>,
    mut places: Query<(&Place, &mut BackgroundColor, &mut BorderColor)>,
    mut images: Query<(&PlacePicture, &mut ImageNode)>,
    mut numbers: Query<&mut Visibility, With<PlaceNumber>>,
    mut chosen: Single<&mut Text, With<Chosen>>,
) {
    let on = *screen.get() == Screen::Playing;
    show(&mut wheel, on && picker.is_open());
    // A loudspeaker stays there for as long as it is on: nobody should talk through it without knowing.
    let used = if emotes.is_loud() { Some(LOUDSPEAKER) } else { picker.done.map(|d| d.0) }.filter(|_| on && !picker.is_open());
    show(&mut done, used.is_some());
    if let Some(emote) = used {
        let want = pictures.of(emote);
        if done_picture.image != want {
            done_picture.image = want;
        }
    }
    if !picker.is_open() {
        return;
    }
    let choices = cars::places(&settings, &game);
    for (place, mut fill, mut edge) in &mut places {
        let it = picker.choice == Some(place.0);
        fill.set_if_neq(BackgroundColor(if it { ACCENT } else { PANEL }));
        edge.set_if_neq(BorderColor::all(if it { CREAM } else { DIM }));
    }
    for (place, mut image) in &mut images {
        let want = pictures.of(choices[place.0].emote(&settings));
        if image.image != want {
            image.image = want;
        }
    }
    for mut number in &mut numbers {
        show(&mut number, controls.device == Device::Keyboard);
    }
    let name = picker.choice.map_or("", |i| choices[i].name(&settings));
    if chosen.0 != name {
        chosen.0 = name.into();
    }
}

/// What the others show, over their names. Nothing from those who are muted or blocked.
fn signs(
    (emotes, session, voice, pictures): (Res<Emotes>, Res<Session>, Res<Voice>, Res<Pictures>),
    mut signs: Query<(&Sign, &mut Node)>,
    mut images: Query<(&SignPicture, &mut ImageNode)>,
) {
    let shown = |i: usize| session.remotes.get(i).filter(|r| voice.gain(r.id) > 0.0).and_then(|r| emotes.picture(r.id));
    for (sign, mut node) in &mut signs {
        let display = if shown(sign.0).is_some() { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    for (sign, mut image) in &mut images {
        let Some(want) = shown(sign.0).map(|e| pictures.of(e)) else { continue };
        if image.image != want {
            image.image = want;
        }
    }
}
