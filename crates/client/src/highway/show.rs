//! What a run shows: the score as it climbs, and at the end what it was worth.
//!
//! The road has to stay free. So there is one number up in the sky, with what it is
//! multiplied by and how long that lasts right under it, and one short line for the latest
//! points. The rest of the ordinary display is hidden, see `hud::Ordinary`.

use bevy::{prelude::*, text::FontSize};
use sim::{COMBO_SECONDS, Event, HALF_ROAD, cutup::{MOST_TIMES, Run, STEP, TOUCHES}};

use super::ROAD;
use crate::{
    Game,
    audio::GameEvent,
    callouts::{Callout, Kind},
    binds::{Action, Names},
    clips::Told,
    finale::thousands,
    hud::{ACCENT, CREAM, DIM, EMPTY, PANEL},
    input::Device,
    menu::{
        Id, Menu,
        ui::{El, INK, Rows, bold, column, line, medium, spring},
    },
    net::Session,
    boards::Boards,
    results::{self, Act, Button},
    scene::Draw,
    settings::Settings,
    track::at,
};

/// So many points of a run are worth one style point.
const STYLE: u32 = 5;
/// Seconds after the crash until the card comes in, and until it stands.
const CARD: (f32, f32) = (0.45, 0.75);
/// And until its buttons can be pressed, so that nobody who still steers chooses one.
const CHOOSE: f32 = 1.1;
/// Buttons that may have been held as it happened count from here on.
pub const AGAIN: f32 = 0.35;
/// The latest points stay this long, and more of them within that time are added up.
const FEED: f32 = 1.3;

/// How a run ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wreck {
    /// Real seconds since then.
    pub age: f32,
    points: u32,
    /// The best one before it, if it counts.
    before: Option<u32>,
    style: u32,
    /// The match ended, and not the run.
    late: bool,
    /// No other run comes after it, as the time of the match is up.
    pub last: bool,
    /// It was a truck, and how far they had come: the traffic and the wreck go on.
    truck: bool,
    driven: f32,
}

impl Wreck {
    /// Saves what there is to save at once, so that quitting loses nothing. `best`: of the runs
    /// before it in a match, which start anywhere and so are nothing to compare with those alone.
    pub fn new(w: &sim::World, settings: &mut Settings, counts: bool, best: Option<u32>) -> Self {
        let points = w.points();
        // Their own best goes by the usual tires, as the leaderboards do. In a match all are among themselves.
        let ranks = counts && (best.is_some() || w.tires() == sim::Tires::Street);
        let before = ranks.then_some(best.unwrap_or(settings.cut_up_best));
        let style = if counts { points / STYLE } else { 0 };
        if counts {
            if ranks && best.is_none() {
                settings.cut_up_best = settings.cut_up_best.max(points);
            }
            settings.style_points = settings.style_points.saturating_add(style);
        }
        let late = best.is_some() && w.crashes == 0;
        let truck = w.traffic.vehicles.iter().enumerate().any(|(i, v)| {
            v.kind == sim::Kind::Truck && w.vehicle(i).is_some_and(|b| (b.s - w.car.s).abs() < 14.0 && (b.x - w.car.x).abs() < 3.6)
        });
        Self { age: 0.0, points, before, style, late, last: late, truck, driven: w.driven_in_run() as f32 }
    }
}

/// How fast time goes by after the crash. It ends in a still picture.
pub fn pace(age: f32) -> f32 {
    let t = ((age - 1.2) / 3.0).clamp(0.0, 1.0);
    0.26 * (1.0 - t * t * (3.0 - 2.0 * t))
}

/// Where the camera is on the road, as `x` and `s`.
fn stand(car: &sim::Car, age: f32) -> (f32, f32) {
    // From the side with more room.
    let side = if car.x > 0.0 { -1.0 } else { 1.0 };
    let turn = 0.35 + 0.75 * (1.0 - (-age * 0.7).exp());
    ((car.x + side * turn.sin() * 7.5).clamp(-HALF_ROAD + 0.6, HALF_ROAD - 0.6), car.s - turn.cos() * 7.5)
}

/// The traffic goes on after a crash, and nobody may drive through the picture.
pub fn in_the_way(game: &Game, b: &sim::Body, wreck: bool) -> bool {
    let Some(end) = game.wreck.filter(|_| game.spectates.is_none()) else { return false };
    let car = &game.world.car;
    let eye = stand(car, end.age);
    // What was hit is part of the picture, unless the camera would be inside of it.
    let reach = if wreck { 3 } else { 8 };
    (0..=reach).any(|i| {
        let t = i as f32 / 10.0;
        let (x, s) = (eye.0 + (car.x - eye.0) * t, eye.1 + (car.s - eye.1) * t);
        (x - b.x).abs() < b.half_width + 0.8 && (s - b.s).abs() < b.half_length + 1.2
    })
}

/// The camera leaves its place behind the car and comes round to its side.
pub fn shot(game: &Game, age: f32, last: (Vec3, Vec3, f32)) -> (Vec3, Vec3, f32) {
    let car = &game.world.car;
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (x, s) = stand(car, age);
    let eye = at(ROAD, x, 1.9, s);
    let to = at(ROAD, car.x, 0.8, car.s);
    // The card is on the right, so the car goes to the left of the middle.
    let right = (to - eye).cross(Vec3::Y).normalize_or_zero();
    let aim = to + right * 2.1;
    let t = ease((age / 0.7).min(1.0));
    (last.0.lerp(eye, t), last.1.lerp(aim, t), last.2 + (50.0 - last.2) * t)
}

#[derive(Component, Clone, Copy, PartialEq)]
enum Label {
    Score,
    Times,
}

#[derive(Component)]
struct Dash;
/// The multiplier and all that belongs to it.
#[derive(Component)]
struct Combo;
#[derive(Component)]
struct Left;
/// One of the steps to the next multiplier.
#[derive(Component)]
struct Pip(u32);
/// One of the touches that are left until the points start over.
#[derive(Component)]
struct Spare(u8);

/// The points as they are shown, which run after the real ones.
#[derive(Resource, Default)]
struct Feed {
    shown: f32,
    combo: u32,
    /// How much bigger the number is for a moment.
    pop: f32,
    /// The best one was passed in this run.
    beaten: bool,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Feed>()
        .add_systems(Startup, setup)
        .add_systems(Update, (hear, draw).chain().after(Draw).in_set(Told));
}

struct Fonts {
    bold: Handle<Font>,
}

impl Fonts {
    fn new(assets: &AssetServer) -> Self {
        Self {
            bold: assets.load("embedded://zoomer/fonts/Kanit-BoldItalic.ttf"),
        }
    }

    fn write(&self, text: impl ToString, size: f32, color: Color) -> (Text, TextFont, TextColor) {
        (Text::new(text.to_string()), TextFont { font: self.bold.clone().into(), font_size: FontSize::Px(size), ..default() }, TextColor(color))
    }
}

fn shadow(size: f32) -> TextShadow {
    TextShadow { offset: Vec2::splat(size), color: Color::srgb(0.14, 0.11, 0.23) }
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    let fonts = Fonts::new(&assets);
    let top = Node {
        position_type: PositionType::Absolute,
        top: px(6),
        width: percent(100),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        ..default()
    };
    commands.spawn((Dash, top, Visibility::Hidden)).with_children(|all| {
        all.spawn((Label::Score, fonts.write("0", 76.0, CREAM), shadow(4.0), UiTransform::default()));
        all.spawn((
            Combo,
            Node { align_items: AlignItems::Center, column_gap: px(12), margin: UiRect::top(px(-14)), padding: UiRect::axes(px(14), px(0)), ..default() },
            BackgroundColor(PANEL),
        ))
        .with_children(|row| {
            // As wide as the widest, so that nothing moves.
            row.spawn(Node { width: px(58), justify_content: JustifyContent::Center, ..default() })
                .with_children(|it| _ = it.spawn((Label::Times, fonts.write("", 34.0, ACCENT))));
            row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(5), ..default() }).with_children(|it| {
                it.spawn(Node { column_gap: px(5), ..default() }).with_children(|pips| {
                    for i in 0..STEP {
                        pips.spawn((Pip(i), Node { width: px(41), height: px(7), ..default() }, BackgroundColor(EMPTY)));
                    }
                });
                it.spawn((Node { width: px(179), height: px(5), ..default() }, BackgroundColor(EMPTY)))
                    .with_children(|bar| _ = bar.spawn((Left, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(CREAM))));
            });
            row.spawn(Node { column_gap: px(5), margin: UiRect::left(px(6)), ..default() }).with_children(|it| {
                for i in 0..TOUCHES {
                    it.spawn((Spare(i), Node { width: px(9), height: px(18), ..default() }, BackgroundColor(CREAM)));
                }
            });
        });
    });
}

/// Puts what happened into one line, which `callouts` shows under the multiplier.
fn hear(
    time: Res<Time<Real>>,
    mut game: ResMut<Game>,
    settings: Res<Settings>,
    session: Res<Session>,
    mut events: MessageReader<GameEvent>,
    mut feed: ResMut<Feed>,
    mut before: Local<Option<f32>>,
) {
    // Said twice, so that nobody has to keep an eye on the clock. After that it has a color, and ticks.
    let left = super::time_left(&game, &session);
    if let (Some(was), Some(left)) = (std::mem::replace(&mut *before, left), left)
        && let Some((_, what)) = [(60.0, "1 MINUTE LEFT"), (30.0, "30 SECONDS LEFT")].into_iter().find(|(at, _)| was > *at && left <= *at)
    {
        game.callouts.feed(Callout::new(Kind::News, what, FEED + 1.2));
    }
    if !game.world.is_cut_up() {
        events.clear();
        return;
    }
    let Game { world: w, callouts, .. } = &mut *game;
    let dt = time.delta_secs().min(0.05);
    let points = w.stretch() as f32;
    if points < feed.shown {
        // Another run, or the third touch in this one.
        let beaten = feed.beaten && w.points() > w.stretch();
        *feed = Feed { beaten, ..default() };
    }
    let feed = &mut *feed;
    feed.pop = (feed.pop - dt * 5.0).max(0.0);
    // Quick, but one sees it run.
    feed.shown += (points - feed.shown) * (1.0 - (-dt * 11.0).exp());
    if points - feed.shown < 0.5 {
        feed.shown = points;
    }
    for GameEvent(event) in events.read() {
        let (points, what) = match *event {
            Event::Threaded(points) => (points, "THREADED"),
            Event::CutUp(left, tight, points) => (points, if tight { "SQUEEZED IN" } else if left < 0.4 { "LAST SECOND" } else { "CUT UP" }),
            Event::NearMiss(gap, points) => (points, if gap < 0.45 { "PAINT TO PAINT" } else { "CLOSE" }),
            Event::Overtook(points) => (points, "FLYING BY"),
            Event::Together(points) => (points, "SAME CUT"),
            Event::Touched(left) => {
                let what = match left {
                    0 => "BACK TO ZERO",
                    1 => "TOUCHED, 1 LEFT",
                    _ => "TOUCHED, 2 LEFT",
                };
                callouts.feed(Callout::new(Kind::Trouble, what, FEED + 0.5));
                continue;
            }
            _ => continue,
        };
        // Merely fast is the least there is to say.
        let what = match what {
            "FLYING BY" => callouts.fed().unwrap_or(what).into(),
            "SAME CUT" => what.into(),
            _ if w.is_on_one_wheel() => format!("{what} ON ONE WHEEL"),
            _ => what.to_string(),
        };
        callouts.feed(Callout::new(Kind::Cut, what, FEED).worth(points));
        feed.pop = feed.pop.max((points / 900.0).clamp(0.25, 1.0));
    }
    feed.combo = w.combo;
    let best = if w.is_guided() { session.own_best() } else { settings.cut_up_best };
    if !feed.beaten && best > 0 && w.points() > best && w.phase == sim::Phase::Playing {
        feed.beaten = true;
        callouts.feed(Callout::new(Kind::Golf, "NEW BEST", FEED + 1.2));
    }
}

fn draw(
    game: Res<Game>,
    menu: Res<Menu>,
    feed: Res<Feed>,
    mut dash: Single<&mut Visibility, With<Dash>>,
    mut labels: Query<(&Label, &mut Text, &mut TextColor, Option<&mut UiTransform>)>,
    mut combo: Single<&mut BackgroundColor, (With<Combo>, Without<Pip>, Without<Spare>)>,
    mut pips: Query<(&Pip, &mut BackgroundColor), (Without<Combo>, Without<Spare>)>,
    mut spares: Query<(&Spare, &mut BackgroundColor), Without<Combo>>,
    mut left: Single<&mut Node, With<Left>>,
) {
    let w = &game.world;
    // In a match it begins with a look at everybody.
    let on = w.is_cut_up() && !menu.open && game.wreck.is_none() && w.phase == sim::Phase::Playing;
    dash.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    if !on {
        return;
    }
    let times = Run::times(w.combo);
    for (label, mut text, mut color, scale) in &mut labels {
        let (new, ink) = match label {
            Label::Score => (thousands(feed.shown as u32), CREAM),
            Label::Times => (format!("x{times}"), if times > 1 { ACCENT } else { DIM }),
        };
        if text.0 != new {
            text.0 = new;
        }
        color.set_if_neq(TextColor(ink));
        if let Some(mut scale) = scale {
            scale.set_if_neq(UiTransform::from_scale(Vec2::splat(1.0 + 0.10 * feed.pop)));
        }
    }
    combo.set_if_neq(BackgroundColor(PANEL));
    let full = if times == MOST_TIMES { STEP } else { w.combo % STEP };
    for (pip, mut color) in &mut pips {
        color.set_if_neq(BackgroundColor(if pip.0 < full { ACCENT } else { EMPTY }));
    }
    let touches = w.cut.map_or(0, |run| run.touches);
    for (spare, mut color) in &mut spares {
        color.set_if_neq(BackgroundColor(if spare.0 < TOUCHES - touches { CREAM } else { EMPTY }));
    }
    // In steps of a pixel or so, as any change makes the whole page get laid out again.
    let share = if w.combo > 0 { (w.combo_left / COMBO_SECONDS).clamp(0.0, 1.0) } else { 0.0 };
    let width = percent((share * 60.0).ceil() / 60.0 * 100.0);
    if left.width != width {
        left.width = width;
    }
}

/// Whether the card is up.
pub fn is_told(game: &Game) -> bool {
    !game.backdrop && game.spectates.is_none() && game.wreck.is_some_and(|it| it.age >= CARD.0)
}

/// Whether its buttons can be pressed. Until then any press for one of them just begins the next run.
pub fn may_choose(game: &Game) -> bool {
    is_told(game) && game.wreck.is_some_and(|it| !it.last && it.age >= CHOOSE)
}

/// How far the card has slid in, and its points have counted up.
pub fn come(game: &Game) -> (f32, f32) {
    let age = game.wreck.map_or(f32::MAX, |it| it.age);
    let ease = |from: f32, to: f32| 1.0 - (1.0 - ((age - from) / (to - from)).clamp(0.0, 1.0)).powi(3);
    (ease(CARD.0, CARD.1), ease(CARD.0, CHOOSE))
}

/// All that the card says about a run that is over.
pub struct Report {
    headline: &'static str,
    points: u32,
    new: bool,
    compared: String,
    facts: [(&'static str, String); 5],
    style: u32,
    /// What became of it on the leaderboards, and what is next there. Both have their place from the start.
    board: Option<[String; 2]>,
    buttons: Vec<Button>,
    /// In a match, under the list of everybody.
    lower: bool,
}

pub fn report(game: &Game, session: &Session, settings: &Settings, boards: &Boards, names: Names) -> Option<Report> {
    let (w, run, wreck) = (&game.world, game.world.cut?, game.wreck?);
    const HEADLINES: [&str; 5] = ["WRECKED", "OUT OF ROOM", "THAT WAS A TRUCK", "NO GAP THERE", "CALL A TOW"];
    // Only true if it was one.
    let pick = if wreck.truck { 2 } else { [0, 1, 3, 4][wreck.points as usize % 4] };
    let (new, compared) = match wreck.before {
        _ if game.is_watching() => (false, format!("{}'s run", game.shows().unwrap_or("Somebody"))),
        None if !game.helped && w.tires() != sim::Tires::Street => (false, "Not on street tires".into()),
        None => (false, "The computer drove".into()),
        Some(0) => (true, "Your first run".into()),
        Some(best) if wreck.points > best => (true, format!("{} better", thousands(wreck.points - best))),
        Some(best) => (false, format!("Your best is {}", thousands(best))),
    };
    let (minutes, seconds) = (w.clock as u32 / 60, w.clock as u32 % 60);
    let again = Button::new(Id::Restart, "Go again", results::again(names));
    let clip = Button::new(Id::SaveClip, "Save a clip", String::new());
    let ranked = game.week.is_some() && !game.helped && !game.is_watching() && !w.is_guided();
    let board = ranked.then(|| [boards.fate.text(boards.rode), boards.goal(w).unwrap_or_default()]);
    let buttons = if game.is_watching() {
        vec![Button::new(Id::QuitToMenu, "Back to the leaderboards", String::new())]
    } else if wreck.last {
        vec![]
    } else if w.is_guided() {
        let key = names.one(Action::Camera).filter(|_| names.device == Device::Keyboard).unwrap_or_default();
        let off = !session.runners.iter().any(|r| r.going);
        vec![again, Button { off, ..Button::new(Id::WatchOthers, "Watch", key) }, clip]
    } else {
        let board = board.is_some().then(|| Button::new(Id::ThisBoard, "Leaderboard", String::new()));
        [again].into_iter().chain(board).chain([clip, Button::new(Id::QuitToMenu, "Main menu", String::new())]).collect()
    };
    Some(Report {
        headline: if wreck.late { "TIME'S UP" } else { HEADLINES[pick] },
        points: wreck.points,
        new,
        compared,
        facts: [
            ("Distance", settings.units.course(wreck.driven)),
            ("Time", format!("{minutes}:{seconds:02}")),
            ("Best multiplier", format!("x{}", Run::times(run.best_combo))),
            ("Near misses", thousands(w.near_misses)),
            ("Threaded", thousands(run.threads)),
        ],
        style: wreck.style,
        board,
        buttons,
        lower: w.is_guided(),
    })
}

/// The card, on the right of the car.
pub fn card(it: &Report, focus: Option<Id>) -> El {
    let rule = || El::new(Node { height: px(2), margin: UiRect::vertical(px(12)), flex_shrink: 0.0, ..default() }).fill(EMPTY);
    let fact = |name: &str, value: String, ink| line(0.0).kids([medium(name, 23.0, DIM), spring(), bold(value, 23.0, ink)]);
    // Its line is much taller than its digits.
    let mut points = bold("", 98.0, CREAM).shadow(4.0);
    (points.node.margin, points.act) = (UiRect::new(px(0), px(0), px(-20), px(-14)), Some(Act::Points(it.points)));
    let mut chip = El::new(Node { padding: UiRect::axes(px(10), px(1)), ..default() }).fill(ACCENT);
    chip = chip.kids([bold("NEW BEST", 28.0, INK)]);
    let ink = if it.new { ACCENT } else { CREAM };
    let compared = if it.new { bold(&it.compared, 26.0, ink) } else { medium(&it.compared, 26.0, ink) };
    let mut all = El::new(Node {
        position_type: PositionType::Absolute,
        right: px(70),
        top: percent(if it.lower { 23 } else { 17 }),
        width: px(results::WIDE),
        flex_direction: FlexDirection::Column,
        padding: UiRect::axes(px(26), px(16)),
        border: UiRect::left(px(6)),
        ..default()
    });
    all = all.fill(PANEL).edge(ACCENT).kids([bold(it.headline, 36.0, CREAM), points, line(14.0).kids(it.new.then_some(chip)).kids([compared]), rule()]);
    all = all.kids(it.facts.iter().map(|(name, value)| fact(name, value.clone(), CREAM)));
    all = all.kids((it.style > 0).then(|| fact("For the shop", format!("+{} style points", thousands(it.style)), ACCENT)));
    for (text, ink) in it.board.iter().flatten().zip([ACCENT, CREAM]) {
        let mut row = line(0.0).kids([medium(text, 23.0, ink)]);
        row.node.height = px(34);
        all = all.kids([row]);
    }
    if it.buttons.is_empty() {
        all = all.kids([rule(), medium("That was the last one. Results are next", 23.0, CREAM)]);
    } else {
        let mut buttons = column(6.0).kids(results::all_buttons(&it.buttons, 1, Rows(focus, 0)));
        buttons.node.margin = UiRect::top(px(14));
        all = all.kids([buttons]);
    }
    all.act = Some(Act::Slide);
    El::new(Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }).kids([all])
}
