//! What people say when something worth mocking happens, as captions at the bottom of
//! the screen. The words are in `lines.txt`; this decides who speaks, and when.

use std::collections::HashSet;

use bevy::{prelude::*, text::FontSize};
use sim::{CarKind, Event, Mode, Phase};

use super::{Dice, cast::CAST};
use crate::{
    Game,
    audio::GameEvent,
    hud::{ACCENT, CREAM, PANEL},
    legends,
    menu::{INK, Menu},
    net::Session,
    results,
    settings::Settings,
};

const LINES: &str = include_str!("lines.txt");
const COMMENTATOR: &str = "Desmond Hush, commentary";
/// The commentator is the voice of the game, so he gets to speak this often.
const HIS_SHARE: f32 = 0.62;
/// Seconds of quiet after somebody has spoken.
const QUIET: f32 = 9.0;
/// The colors of the car club.
const MINT: Color = Color::srgb(0.62, 0.85, 0.745);
/// Of the police radio.
const BLUE: Color = Color::srgb(0.18, 0.26, 0.55);
/// Of the vest that Phil wears.
const VEST: Color = Color::srgb(0.95, 0.60, 0.30);
/// Of the name of the DJ on his table.
const LIME: Color = Color::srgb(0.74, 0.95, 0.35);
/// How many times more likely a normal line is than a rare one.
const COMMON: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Moment {
    Start,
    Whiff,
    Hit,
    Streak,
    Crash,
    Pileup,
    Overshoot,
    Holed,
    Finish,
    /// Took a car that wasn't theirs.
    Steal,
    /// Was hit while out of the car.
    Thrown,
    /// Lost a car to a player. Only for strangers.
    Robbed,
    /// A legendary car is about. For the commentator.
    Rumor,
    /// Its driver notices who is after them, swerves out of reach, gives up, or is rid of them.
    Chased,
    Dodge,
    Caught,
    Escape,
    /// Mini golf: the first tee, a hole in one, any other ball in the cup, and ten strokes.
    Tee,
    Ace,
    Sunk,
    Ten,
    /// Getaway, over the radio.
    Heist,
    Bag,
    Swap,
    Lost,
    Spikes,
    Flat,
    Van,
    Close,
    Busted,
    Away,
    Outlasted,
    /// Odd jobs at the mall, for Phil: the four of them, what goes wrong, and the end of one.
    Slide,
    Errand,
    Parking,
    Rounds,
    Late,
    Spilt,
    Scratched,
    Paid,
    Tomorrow,
    /// Somebody has asked for one, has tipped him for one, or for some quiet. For the DJ.
    Song,
    Tip,
    Hush,
    /// What the commentator says instead: at the start of a race on dirt and after its end, and when somebody came off a bike.
    Clay,
    Home,
    Spill,
}

impl Moment {
    const ALL: [Moment; 47] = [
        Moment::Start,
        Moment::Whiff,
        Moment::Hit,
        Moment::Streak,
        Moment::Crash,
        Moment::Pileup,
        Moment::Overshoot,
        Moment::Holed,
        Moment::Finish,
        Moment::Steal,
        Moment::Thrown,
        Moment::Robbed,
        Moment::Rumor,
        Moment::Chased,
        Moment::Dodge,
        Moment::Caught,
        Moment::Escape,
        Moment::Tee,
        Moment::Ace,
        Moment::Sunk,
        Moment::Ten,
        Moment::Heist,
        Moment::Bag,
        Moment::Swap,
        Moment::Lost,
        Moment::Spikes,
        Moment::Flat,
        Moment::Van,
        Moment::Close,
        Moment::Busted,
        Moment::Away,
        Moment::Outlasted,
        Moment::Slide,
        Moment::Errand,
        Moment::Parking,
        Moment::Rounds,
        Moment::Late,
        Moment::Spilt,
        Moment::Scratched,
        Moment::Paid,
        Moment::Tomorrow,
        Moment::Song,
        Moment::Tip,
        Moment::Hush,
        Moment::Clay,
        Moment::Home,
        Moment::Spill,
    ];

    /// As written in `lines.txt`.
    fn key(self) -> &'static str {
        match self {
            Moment::Start => "start",
            Moment::Whiff => "whiff",
            Moment::Hit => "hit",
            Moment::Streak => "streak",
            Moment::Crash => "crash",
            Moment::Pileup => "pileup",
            Moment::Overshoot => "overshoot",
            Moment::Holed => "holed",
            Moment::Finish => "finish",
            Moment::Steal => "steal",
            Moment::Thrown => "thrown",
            Moment::Robbed => "robbed",
            Moment::Rumor => "rumor",
            Moment::Chased => "chased",
            Moment::Dodge => "dodge",
            Moment::Caught => "caught",
            Moment::Escape => "escape",
            Moment::Tee => "tee",
            Moment::Ace => "ace",
            Moment::Sunk => "sunk",
            Moment::Ten => "ten",
            Moment::Heist => "heist",
            Moment::Bag => "bag",
            Moment::Swap => "swap",
            Moment::Lost => "lost",
            Moment::Spikes => "spikes",
            Moment::Flat => "flat",
            Moment::Van => "van",
            Moment::Close => "close",
            Moment::Busted => "busted",
            Moment::Away => "away",
            Moment::Outlasted => "outlasted",
            Moment::Slide => "slide",
            Moment::Errand => "errand",
            Moment::Parking => "parking",
            Moment::Rounds => "rounds",
            Moment::Late => "late",
            Moment::Spilt => "spilt",
            Moment::Scratched => "scratched",
            Moment::Paid => "paid",
            Moment::Tomorrow => "tomorrow",
            Moment::Song => "song",
            Moment::Tip => "tip",
            Moment::Hush => "hush",
            Moment::Clay => "clay",
            Moment::Home => "home",
            Moment::Spill => "spill",
        }
    }

    /// The same for the commentator, who has other words for it on dirt, and for riders.
    fn told(self, dirt: bool, rides: bool) -> Self {
        match self {
            Moment::Start if dirt => Moment::Clay,
            Moment::Finish if dirt => Moment::Home,
            Moment::Crash if rides => Moment::Spill,
            _ => self,
        }
    }

    /// How often anybody has something to say about it.
    fn chance(self) -> f32 {
        match self {
            Moment::Start => 0.7,
            Moment::Whiff => 0.9,
            Moment::Hit => 0.35,
            Moment::Streak => 0.5,
            Moment::Crash | Moment::Thrown => 0.75,
            Moment::Steal | Moment::Sunk => 0.5,
            Moment::Pileup => 0.3,
            Moment::Overshoot => 0.9,
            // Whoever says the others decides that for themselves.
            _ => 1.0,
        }
    }

    /// The end of a round is worth interrupting for.
    fn urgent(self) -> bool {
        matches!(self, Moment::Holed | Moment::Finish | Moment::Ace)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Commentator,
    /// A place in the cast.
    Driver(u8),
    /// The car club on Rough Side, when somebody touches their cars.
    Crew,
    /// Whoever was driving the car that a player took.
    Stranger,
    /// The police radio, in Getaway.
    Dispatch,
    /// Phil Lott, who minds the lot of the mall.
    Phil,
    /// DJ Mulligan, beside the doors of it.
    Dj,
    /// The driver of a legendary car.
    Legend(CarKind),
}

struct Line {
    who: Who,
    moment: Moment,
    rare: bool,
    /// What they said about it the last time, maybe in another round.
    last: bool,
    text: &'static str,
}

/// Skips anything it can't read, which a test then complains about.
fn read(text: &'static str) -> Vec<Line> {
    let mut who = None;
    let mut lines = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            let driver = CAST.iter().position(|p| p.key == name);
            who = match name {
                "commentator" => Some(Who::Commentator),
                "crew" => Some(Who::Crew),
                "stranger" => Some(Who::Stranger),
                "dispatch" => Some(Who::Dispatch),
                "phil" => Some(Who::Phil),
                "dj" => Some(Who::Dj),
                _ => driver.map(|i| Who::Driver(i as u8)).or_else(|| legends::drivers::named(name).map(Who::Legend)),
            };
            continue;
        }
        let Some((moment, words)) = line.split_once(": ").filter(|_| !line.starts_with('#')) else {
            continue;
        };
        let rare = moment.ends_with('*');
        let moment = Moment::ALL.into_iter().find(|m| m.key() == moment.trim_end_matches('*'));
        if let (Some(who), Some(moment)) = (who, moment) {
            lines.push(Line { who, moment, rare, last: false, text: words.trim() });
        }
    }
    lines
}

#[derive(Resource)]
pub struct Barks {
    lines: Vec<Line>,
    /// Lines already heard in this round.
    used: HashSet<usize>,
    dice: Dice,
    quiet: f32,
    /// What is on screen: which line, for how long so far, and how long in all.
    now: Option<(usize, f32, f32)>,
}

impl Barks {
    pub fn new(dice: Dice) -> Self {
        Self { lines: read(LINES), used: HashSet::new(), dice, quiet: 0.0, now: None }
    }

    fn new_round(&mut self) {
        self.used.clear();
        self.now = None;
        self.quiet = 0.0;
    }

    /// Something happened. Mostly nobody says anything about it.
    fn hear(&mut self, moment: Moment, told: Moment, driver: Option<u8>, commentator: bool) {
        if !moment.urgent() && (self.quiet > 0.0 || self.now.is_some()) {
            return;
        }
        if self.dice.share() >= moment.chance() {
            return;
        }
        let (his, theirs) = (commentator.then_some(Who::Commentator), driver.map(Who::Driver));
        let his_turn = self.dice.share() < HIS_SHARE;
        let order = if his_turn { [his, theirs] } else { [theirs, his] };
        for who in order.into_iter().flatten() {
            if self.say(who, if who == Who::Commentator { told } else { moment }) {
                return;
            }
        }
    }

    /// Speaks up unless somebody else is talking, or only just has been.
    pub fn butt_in(&mut self, who: Who, moment: Moment) -> bool {
        self.now.is_none() && self.quiet < QUIET * 0.6 && self.say(who, moment)
    }

    /// Somebody's words are on screen.
    pub fn busy(&self) -> bool {
        self.now.is_some()
    }

    /// Returns false if this person has nothing new to say about it.
    pub fn say(&mut self, who: Who, moment: Moment) -> bool {
        let mut hat = Vec::new();
        // Not the same as the last time, unless there is nothing else.
        for again in [false, true] {
            for (i, line) in self.lines.iter().enumerate() {
                if line.who == who && line.moment == moment && line.last == again && !self.used.contains(&i) {
                    hat.extend(std::iter::repeat_n(i, if line.rare { 1 } else { COMMON }));
                }
            }
            if !hat.is_empty() {
                break;
            }
        }
        if hat.is_empty() {
            return false;
        }
        let line = hat[self.dice.below(hat.len())];
        for (i, l) in self.lines.iter_mut().enumerate().filter(|(_, l)| l.who == who && l.moment == moment) {
            l.last = i == line;
        }
        self.used.insert(line);
        self.quiet = QUIET;
        // Long enough to read with half an eye on the road.
        let length = 2.0 + self.lines[line].text.len() as f32 * 0.045;
        self.now = Some((line, 0.0, length));
        true
    }

    fn tick(&mut self, dt: f32) {
        match &mut self.now {
            Some((_, age, length)) => {
                *age += dt;
                if age > length {
                    self.now = None;
                }
            }
            None => self.quiet = (self.quiet - dt).max(0.0),
        }
    }
}

// ------------------------------------------------------------- In the game

#[derive(Component)]
struct Caption;
#[derive(Component)]
struct Strip;
#[derive(Component)]
struct NameTag;
#[derive(Component)]
struct Name;
#[derive(Component)]
struct Words;

pub fn plugin(app: &mut App) {
    app.insert_resource(Barks::new(Dice::new()))
        .add_systems(Startup, setup)
        .add_systems(Update, (listen, caption).chain().after(crate::scene::Draw).in_set(crate::clips::Told));
}

/// What `listen` remembers from one frame to the next.
#[derive(Default)]
struct Before {
    clock: f32,
    /// How far ahead the ball was.
    gap: f32,
    since_hit: f32,
    near_misses: u32,
    /// How long the run was at the last of them.
    combo: u32,
}

fn listen(
    game: Res<Game>,
    settings: Res<Settings>,
    menu: Res<Menu>,
    time: Res<Time<Real>>,
    mut events: MessageReader<GameEvent>,
    mut barks: ResMut<Barks>,
    mut before: Local<Before>,
) {
    if menu.open || game.paused {
        events.clear();
        return;
    }
    let w = &game.world;
    let dt = time.delta_secs().min(0.05);
    barks.tick(dt);
    // The replay of a crash is no new round.
    if game.film.is_rolling() {
        events.clear();
        return;
    }
    if w.clock < before.clock {
        barks.new_round();
        *before = Before::default();
    }
    let mut moments = Vec::new();
    if before.clock < 0.6 && w.clock >= 0.6 {
        moments.push(if w.putt.is_some() { Moment::Tee } else { Moment::Start });
    }
    before.clock = w.clock;
    before.since_hit += dt;
    for GameEvent(event) in events.read() {
        match *event {
            Event::Hit(speed) => {
                before.since_hit = 0.0;
                if speed > 45.0 {
                    moments.push(Moment::Hit);
                }
            }
            Event::Crash => moments.push(Moment::Crash),
            Event::Pileup(_, force) if force > 8.0 => moments.push(Moment::Pileup),
            Event::TooFast => moments.push(Moment::Overshoot),
            Event::GotIn if w.ride != w.own(w.me as usize) => moments.push(Moment::Steal),
            Event::Thrown(_) => moments.push(Moment::Thrown),
            Event::Holed => moments.push(Moment::Holed),
            Event::Sunk(_, strokes) => moments.push(if strokes == 1 { Moment::Ace } else { Moment::Sunk }),
            Event::GaveUp(_) => moments.push(Moment::Ten),
            Event::Finished => moments.push(Moment::Finish),
            _ => {}
        }
    }
    // Drifts keep a run going too, but these lines are about the cars that were missed.
    // Once in a run is enough: after that the eyes belong on the road.
    // A new run starts from nothing.
    before.combo = before.combo.min(w.combo);
    if w.near_misses > before.near_misses {
        if before.combo < 4 && w.combo >= 4 {
            moments.push(Moment::Streak);
        }
        before.combo = w.combo;
    }
    before.near_misses = w.near_misses;

    // Drove right past the ball without touching it.
    let gap = w.ball.pos.s - w.car.s;
    let passed = before.gap > 0.0 && gap <= 0.0 && before.gap - gap < 10.0;
    before.gap = gap;
    let close = (w.ball.pos.x - w.car.x).abs() < 5.5 && w.car.speed > 18.0;
    if passed && close && before.since_hit > 0.7 && w.mode == Mode::Golf && w.phase == Phase::Playing {
        moments.push(Moment::Whiff);
    }

    let driver = settings.drivers_talk.then_some(settings.driver.voice);
    for moment in moments {
        barks.hear(moment, moment.told(w.road.is_dirt(), w.car.kind.is_bike()), driver, settings.commentator);
    }
}

/// Two lines rather than one that runs under the speed in the corner.
const BETWEEN: UiRect = UiRect::px(388.0, 388.0, 0.0, 0.0);

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    let font = |name: &str, size: f32| TextFont {
        font: assets.load(format!("embedded://zoomer/fonts/{name}.ttf")).into(),
        font_size: FontSize::Px(size),
        ..default()
    };
    // A strip along the bottom, between the panels in the corners.
    commands
        .spawn((
            Caption,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                bottom: px(26),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: BETWEEN,
                ..default()
            },
            UiTransform::default(),
        ))
        .with_children(|all| {
            all.spawn((
                NameTag,
                Node {
                    padding: UiRect::axes(px(12), px(0)),
                    margin: UiRect::new(px(0), px(330), px(0), px(-5)),
                    ..default()
                },
                ZIndex(1),
                BackgroundColor(ACCENT),
                children![(Name, Text::new(""), font("Kanit-BoldItalic", 19.0), TextColor(INK))],
            ));
            all.spawn((
                Strip,
                Node { padding: UiRect::axes(px(24), px(6)), ..default() },
                BackgroundColor(PANEL),
                children![(
                    Words,
                    Text::new(""),
                    font("Kanit-BoldItalic", 30.0),
                    TextColor(CREAM),
                    TextLayout::justify(Justify::Center),
                )],
            ));
        });
}

fn caption(
    barks: Res<Barks>,
    (menu, session): (Res<Menu>, Res<Session>),
    game: Res<Game>,
    mut all: Single<(&mut Visibility, &mut UiTransform, &mut Node), With<Caption>>,
    mut tag: Single<&mut BackgroundColor, (With<NameTag>, Without<Strip>)>,
    mut strip: Single<&mut BackgroundColor, (With<Strip>, Without<NameTag>)>,
    mut name: Single<(&mut Text, &mut TextColor), (With<Name>, Without<Words>)>,
    mut words: Single<(&mut Text, &mut TextColor), (With<Words>, Without<Name>)>,
) {
    let (visible, place, node) = &mut *all;
    let now = barks.now.filter(|_| !menu.open && !game.paused && game.intro().is_none());
    visible.set_if_neq(if now.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    let Some((line, age, length)) = now else { return };
    let line = &barks.lines[line];
    // Drivers shout in amber. The commentator would never.
    let (who, paper, ink, tag_paper, tag_ink) = match line.who {
        Who::Commentator => (COMMENTATOR, PANEL, CREAM, ACCENT, INK),
        Who::Driver(i) => (CAST[i as usize].name, ACCENT, INK, INK, CREAM),
        Who::Crew => ("The Back Nine Car Club", MINT, INK, INK, MINT),
        Who::Stranger => ("The owner of that car", CREAM, INK, INK, CREAM),
        Who::Dispatch => ("Police radio", BLUE, CREAM, CREAM, INK),
        Who::Phil => ("Phil Lott, parking", VEST, INK, INK, CREAM),
        Who::Dj => ("DJ Mulligan", LIME, INK, INK, LIME),
        Who::Legend(car) => (legends::drivers::name(car), CREAM, INK, ACCENT, INK),
    };
    if words.0.0 != line.text {
        (words.0.0, words.1.0) = (line.text.into(), ink);
        (name.0.0, name.1.0) = (who.into(), tag_ink);
        (tag.0, strip.0) = (tag_paper, paper);
    }
    // Left of the card at the end of a round, right above the black bar of the film.
    let beside = game.world.putt.is_none() && (game.ending().is_some() || results::is_up(&game, &session));
    let bottom = match () {
        _ if beside => percent(13),
        // Above the line that says whom we watch.
        _ if game.onlooker => px(100),
        _ => px(26),
    };
    let margin = if beside { UiRect::right(px(results::WIDE + 20.0)) } else { UiRect::ZERO };
    if (node.bottom, node.margin) != (bottom, margin) {
        (node.bottom, node.margin) = (bottom, margin);
        node.right = if beside { percent(4) } else { px(0) };
        node.padding = if beside { UiRect::ZERO } else { BETWEEN };
    }
    // Slides up from the edge and back down.
    let share = (age / 0.16).min((length - age) / 0.16).clamp(0.0, 1.0);
    place.translation = Val2::px(0.0, (1.0 - share) * (1.0 - share) * 150.0);
    place.rotation = Rot2::radians(-0.026);
}
