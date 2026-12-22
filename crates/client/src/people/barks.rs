//! What people say when something worth mocking happens, as captions at the bottom of
//! the screen. The words are in `lines.txt`; this decides who speaks, and when.

use std::collections::HashSet;

use bevy::{prelude::*, text::FontSize};
use sim::{Event, Mode, Phase};

use super::{Dice, cast::CAST};
use crate::{
    Game,
    audio::GameEvent,
    hud::{ACCENT, CREAM, PANEL},
    menu::{INK, Menu},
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
}

impl Moment {
    const ALL: [Moment; 12] = [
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
            Moment::Steal => 0.5,
            Moment::Pileup => 0.3,
            Moment::Overshoot => 0.9,
            Moment::Holed | Moment::Finish | Moment::Robbed => 1.0,
        }
    }

    /// The end of a round is worth interrupting for.
    fn urgent(self) -> bool {
        matches!(self, Moment::Holed | Moment::Finish)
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
}

struct Line {
    who: Who,
    moment: Moment,
    rare: bool,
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
                _ => driver.map(|i| Who::Driver(i as u8)),
            };
            continue;
        }
        let Some((moment, words)) = line.split_once(": ").filter(|_| !line.starts_with('#')) else {
            continue;
        };
        let rare = moment.ends_with('*');
        let moment = Moment::ALL.into_iter().find(|m| m.key() == moment.trim_end_matches('*'));
        if let (Some(who), Some(moment)) = (who, moment) {
            lines.push(Line { who, moment, rare, text: words.trim() });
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
    fn new(dice: Dice) -> Self {
        Self { lines: read(LINES), used: HashSet::new(), dice, quiet: 0.0, now: None }
    }

    fn new_round(&mut self) {
        self.used.clear();
        self.now = None;
        self.quiet = 0.0;
    }

    /// Something happened. Mostly nobody says anything about it.
    fn hear(&mut self, moment: Moment, driver: Option<u8>, commentator: bool) {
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
            if self.say(who, moment) {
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
        for (i, line) in self.lines.iter().enumerate() {
            if line.who == who && line.moment == moment && !self.used.contains(&i) {
                hat.extend(std::iter::repeat_n(i, if line.rare { 1 } else { COMMON }));
            }
        }
        if hat.is_empty() {
            return false;
        }
        let line = hat[self.dice.below(hat.len())];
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
        .add_systems(Update, (listen, caption).chain().after(crate::scene::Draw));
}

/// What `listen` remembers from one frame to the next.
#[derive(Default)]
struct Before {
    clock: f32,
    /// How far ahead the ball was.
    gap: f32,
    since_hit: f32,
    near_misses: u32,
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
    if w.clock < before.clock {
        barks.new_round();
        *before = Before::default();
    }
    let mut moments = Vec::new();
    if before.clock < 0.6 && w.clock >= 0.6 {
        moments.push(Moment::Start);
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
            Event::Finished => moments.push(Moment::Finish),
            _ => {}
        }
    }
    // Drifts keep a run going too, but these lines are about the cars that were missed.
    if w.near_misses > before.near_misses && w.combo >= 4 {
        moments.push(Moment::Streak);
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
        barks.hear(moment, driver, settings.commentator);
    }
}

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
                width: percent(100),
                bottom: px(26),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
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
                    TextLayout::no_wrap(),
                )],
            ));
        });
}

fn caption(
    barks: Res<Barks>,
    menu: Res<Menu>,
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
    };
    if words.0.0 != line.text {
        (words.0.0, words.1.0) = (line.text.into(), ink);
        (name.0.0, name.1.0) = (who.into(), tag_ink);
        (tag.0, strip.0) = (tag_paper, paper);
    }
    // The list of keys is up before and after a round.
    node.bottom = px(if game.world.phase == Phase::Playing { 26 } else { 270 });
    // Slides up from the edge and back down.
    let share = (age / 0.16).min((length - age) / 0.16).clamp(0.0, 1.0);
    place.translation = Val2::px(0.0, (1.0 - share) * (1.0 - share) * 150.0);
    place.rotation = Rot2::radians(-0.026);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_can_be_read_in_a_hurry() {
        let lines = read(LINES);
        let written = LINES.lines().filter(|l| {
            !l.trim().is_empty() && !l.starts_with(['#', '['])
        });
        assert_eq!(lines.len(), written.count(), "a line has an unknown moment or speaker");
        for (i, line) in lines.iter().enumerate() {
            assert!(line.text.chars().count() <= 64, "too long: {}", line.text);
            assert!(line.text.is_ascii(), "the font may not have this: {}", line.text);
            assert!(!lines[..i].iter().any(|l| l.text == line.text), "twice: {}", line.text);
        }
    }

    #[test]
    fn everybody_has_enough_to_say() {
        let lines = read(LINES);
        let count = |who| lines.iter().filter(|l| l.who == who).count();
        assert!(count(Who::Commentator) >= 60 && count(Who::Stranger) >= 12);
        for i in 0..CAST.len() as u8 {
            assert!(count(Who::Driver(i)) >= 12, "{}", CAST[i as usize].name);
            for moment in Moment::ALL[1..].iter().filter(|m| **m != Moment::Robbed) {
                let any = lines.iter().any(|l| l.who == Who::Driver(i) && l.moment == *moment);
                assert!(any, "{} is silent about {moment:?}", CAST[i as usize].name);
            }
        }
    }

    #[test]
    fn nothing_repeats_within_a_round() {
        let mut barks = Barks::new(Dice(99));
        let mut heard = HashSet::new();
        while barks.say(Who::Commentator, Moment::Crash) {
            assert!(heard.insert(barks.now.unwrap().0));
        }
        let all = barks.lines.iter().filter(|l| {
            l.who == Who::Commentator && l.moment == Moment::Crash
        });
        assert_eq!(heard.len(), all.count());
        barks.new_round();
        assert!(barks.say(Who::Commentator, Moment::Crash));
    }

    #[test]
    fn captions_stay_rare_and_obey_the_settings() {
        let mut barks = Barks::new(Dice(7));
        let mut said = 0;
        // Two minutes of the worst driving imaginable: something every half second.
        for i in 0..1200 {
            let before = barks.now.is_some();
            if i % 5 == 0 {
                barks.hear(Moment::ALL[1 + i / 5 % 6], Some(2), true);
            }
            said += usize::from(!before && barks.now.is_some());
            barks.tick(0.1);
        }
        assert!((6..=11).contains(&said), "{said} captions");

        for (driver, commentator) in [(None, true), (Some(2), false), (None, false)] {
            let mut barks = Barks::new(Dice(5));
            for _ in 0..200 {
                barks.now = None;
                barks.quiet = 0.0;
                barks.hear(Moment::Holed, driver, commentator);
                match barks.now.map(|n| barks.lines[n.0].who) {
                    Some(Who::Commentator) => assert!(commentator),
                    Some(Who::Driver(i)) => assert_eq!(driver, Some(i)),
                    Some(Who::Crew) => unreachable!(),
                    Some(Who::Stranger) => panic!("nobody was robbed"),
                    None => {}
                }
            }
            assert_eq!(barks.used.is_empty(), driver.is_none() && !commentator);
        }
    }

    #[test]
    fn rare_lines_are_rare() {
        let mut barks = Barks::new(Dice(3));
        let rare = (0..3000)
            .filter(|_| {
                barks.new_round();
                barks.say(Who::Commentator, Moment::Hit);
                barks.lines[barks.now.unwrap().0].rare
            })
            .count();
        assert!((10..200).contains(&rare), "{rare} of 3000");
    }
}
