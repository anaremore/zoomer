//! Speed, score, boost and the course strip.

use bevy::{prelude::*, text::FontSize};
use sim::{
    COMBO_SECONDS, COURSE_LENGTH, HOLE_MAX_SPEED, LIVES, Life, MAX_STYLE_STROKES, Mode, Phase, Road, SKIP_AFTER,
    STROKE_SECONDS, STYLE_PER_STROKE,
};

use crate::{
    lot::{casino::table, dj::{self, Dj}, jobs},
    Game, SPACINGS,
    bests::{self, Kind},
    binds::{Action, Group, Labels, Names},
    clips::Told,
    connection::Warning,
    dirt::{self, Laps},
    input::{Controls, Device},
    legends::Prize,
    menu::Menu,
    net::{Session, Status},
    prompts::{Look, Marked, Style, mark},
    scene::Draw,
    settings::Settings,
};

pub const PANEL: Color = Color::srgba(0.14, 0.11, 0.23, 0.92);
pub const CREAM: Color = Color::srgb(0.98, 0.92, 0.81);
pub const ACCENT: Color = Color::srgb(0.96, 0.72, 0.18);
pub const PINK: Color = Color::srgb(1.0, 0.12, 0.55);
pub const DIM: Color = Color::srgb(0.70, 0.64, 0.72);
pub const EMPTY: Color = Color::srgb(0.27, 0.22, 0.38);

#[derive(Component, Clone, Copy, PartialEq)]
enum Label {
    Speed,
    Gear,
    Score,
    Strokes,
    Target,
    Style,
    Combo,
    Ball,
    Message,
    Detail,
    /// The style points paid out at the end, what for, and the total.
    Payout,
    PaidFor,
    Banked,
    Next,
    Help,
    /// The event of Party Night, and its silly rule.
    Party,
    /// How to sprint, where there are signs to read in the middle of the screen.
    Tip,
}

#[derive(Component, Clone, Copy)]
enum Bar {
    Boost,
    Revs,
    Style,
    Combo,
}

#[derive(Component, Clone, Copy)]
enum Pin {
    Car,
    Ball,
}

/// Points at the ball or the cup of mini golf, as seen from the car.
#[derive(Component, Clone, Copy, PartialEq)]
enum Arrow {
    Ball,
    Cup,
}

/// The strip from tee to hole, which means nothing where the holes are small.
#[derive(Component)]
struct Strip;
#[derive(Component)]
struct StylePanel;
/// Is about a round with an end, so Cut Up has a display of its own instead: see `highway::show`.
#[derive(Component)]
struct Ordinary;

/// Holds everything here, so menus can hide it all at once.
#[derive(Component)]
pub struct Hud;
/// Dark bars at the top and bottom of the introduction.
#[derive(Component)]
struct Letterbox;
/// The message and what goes under it.
#[derive(Component)]
struct Announcement;

/// Has dark paper behind it for as long as it says something: clouds, signs and flags stand behind the words.
#[derive(Component)]
struct Backed;

/// Everything that is out of the way during the introduction.
#[derive(Component)]
struct Dials;
/// How fast it goes, and the boost.
#[derive(Component)]
struct Speedometer;
/// The list of all buttons.
#[derive(Component)]
pub struct HelpPanel;
#[derive(Component)]
struct ComboPanel;

/// How a round went, such as "2 under par".
pub fn against_par(strokes: u32, par: u32) -> String {
    match strokes.abs_diff(par) {
        0 => "par".into(),
        n if strokes < par => format!("{n} under par"),
        n => format!("{n} over par"),
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Laps>().add_systems(Startup, setup).add_systems(Update, (dirt::time_laps.before(text), text.after(crate::connection::show), back.after(text), bars, arrows, panels, visibility, rest).after(Draw).in_set(Told));
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    let bold: Handle<Font> = assets.load("embedded://zoomer/fonts/Kanit-BoldItalic.ttf");
    let medium: Handle<Font> = assets.load("embedded://zoomer/fonts/Kanit-MediumItalic.ttf");
    let write = |label: Label, heavy: bool, size: f32, color: Color| {
        (
            Text::new(""),
            TextFont {
                font: if heavy { bold.clone() } else { medium.clone() }.into(),
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
            label,
        )
    };
    let panel = |node: Node| {
        (
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(px(18), px(8)),
                border: UiRect::left(px(6)),
                ..node
            },
            BackgroundColor(PANEL),
            BorderColor::all(ACCENT),
        )
    };
    let bar = |kind: Bar, width: f32, height: f32, color: Color| {
        (
            Node { width: px(width), height: px(height), margin: UiRect::vertical(px(5)), ..default() },
            BackgroundColor(EMPTY),
            children![(
                Node { height: percent(100), width: percent(0), ..default() },
                BackgroundColor(color),
                kind,
            )],
        )
    };

    // The corner of a square, turned.
    let arrow = |to: Arrow, color: Color| {
        let node = Node { width: px(14), height: px(14), border: UiRect::new(px(0), px(4), px(4), px(0)), display: Display::None, ..default() };
        (to, node, BorderColor::all(color), UiTransform::default())
    };

    let hud = commands
        .spawn((Node { width: percent(100), height: percent(100), ..default() }, Hud))
        .id();
    for top in [true, false] {
        let mut node = Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(0),
            ..default()
        };
        if top {
            node.top = px(0);
        } else {
            node.bottom = px(0);
        }
        commands.spawn((ChildOf(hud), Letterbox, node, BackgroundColor(PANEL.with_alpha(1.0))));
    }
    let full = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    };
    let dials = commands.spawn((ChildOf(hud), Dials, full)).id();
    let whole = hud;
    let hud = || ChildOf(dials);
    crate::parts::spawn(&mut commands, dials, medium.clone());
    crate::hexed::spawn(&mut commands, dials, bold.clone(), medium.clone());
    crate::connection::spawn(&mut commands, dials, bold.clone(), medium.clone());
    crate::callouts::spawn(&mut commands, whole);

    commands.spawn((
        hud(),
        Ordinary,
        // Every panel has room for its longest text, so none changes size while driving.
        panel(Node { left: px(28), top: px(24), width: px(350), ..default() }),
        children![
            write(Label::Score, true, 46.0, CREAM),
            write(Label::Strokes, false, 22.0, CREAM),
            write(Label::Target, false, 18.0, DIM),
        ],
    ));
    commands.spawn((
        hud(),
        Speedometer,
        UiTransform::default(),
        panel(Node { right: px(28), bottom: px(28), width: px(350), align_items: AlignItems::End, ..default() }),
        children![
            // 300 km/h has to fit into one line.
            (write(Label::Speed, true, 64.0, CREAM), TextLayout::no_wrap()),
            write(Label::Gear, true, 26.0, ACCENT),
            bar(Bar::Revs, 308.0, 6.0, CREAM),
            bar(Bar::Boost, 308.0, 14.0, ACCENT),
        ],
    ));
    commands.spawn((
        hud(),
        StylePanel,
        panel(Node { right: px(28), top: px(24), width: px(280), align_items: AlignItems::End, ..default() }),
        children![
            write(Label::Style, true, 28.0, CREAM),
            bar(Bar::Style, 238.0, 9.0, PINK),
        ],
    ));
    commands.spawn((
        hud(),
        ComboPanel,
        panel(Node { right: px(28), top: px(120), width: px(280), align_items: AlignItems::End, ..default() }),
        children![
            write(Label::Combo, true, 34.0, ACCENT),
            bar(Bar::Combo, 238.0, 6.0, ACCENT),
        ],
    ));

    // The course from tee to hole, with the car and the ball on it.
    commands
        .spawn((
            hud(),
            Ordinary,
            Node {
                position_type: PositionType::Absolute,
                top: px(30),
                width: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(8),
                ..default()
            },
        ))
        .with_children(|top| {
            top.spawn((Strip, Node { width: percent(40), height: px(8), ..default() }, BackgroundColor(PANEL)))
                .with_children(|strip| {
                    for (pin, color, size) in [(Pin::Car, CREAM, 18.0), (Pin::Ball, PINK, 22.0)] {
                        strip.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                width: px(size),
                                height: px(size),
                                top: px(4.0 - size / 2.0),
                                margin: UiRect::left(px(-size / 2.0)),
                                border: UiRect::all(px(3)),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(color),
                            BorderColor::all(PANEL),
                            pin,
                        ));
                    }
                    strip.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            right: px(-4),
                            top: px(-10),
                            width: px(8),
                            height: px(28),
                            ..default()
                        },
                        BackgroundColor(ACCENT),
                    ));
                });
            top.spawn((
                Node {
                    width: px(370),
                    padding: UiRect::axes(px(12), px(1)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    column_gap: px(16),
                    ..default()
                },
                BackgroundColor(PANEL),
                children![arrow(Arrow::Ball, PINK), write(Label::Ball, false, 19.0, CREAM), arrow(Arrow::Cup, ACCENT)],
            ));
        });

    // Nothing said here may run off the screen: it goes on in the next line.
    let fits = Node { max_width: percent(96), ..default() };
    commands.spawn((
        ChildOf(whole),
        Announcement,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            top: percent(20),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            ..default()
        },
        children![
            (
                write(Label::Message, true, 74.0, CREAM),
                crate::callouts::Under,
                fits.clone(),
                TextLayout::justify(Justify::Center),
                TextShadow { offset: Vec2::splat(4.0), color: Color::srgb(0.14, 0.11, 0.23) },
            ),
            (
                Backed,
                Node { padding: UiRect::axes(px(14), px(4)), ..fits.clone() },
                BackgroundColor(Color::NONE),
                children![(
                    Label::Detail,
                    Node { max_width: percent(100), ..default() },
                    Marked { waits: true, ..Marked::new("", Style { size: 30.0, heavy: false, color: CREAM, shadow: 2.5, center: true, wrap: true }) },
                )],
            ),
            (
                write(Label::Payout, true, 46.0, ACCENT),
                fits.clone(),
                TextShadow { offset: Vec2::splat(3.0), color: Color::srgb(0.14, 0.11, 0.23) },
            ),
            (
                write(Label::PaidFor, false, 22.0, CREAM),
                fits.clone(),
                TextLayout::justify(Justify::Center),
                TextShadow { offset: Vec2::splat(2.0), color: Color::srgb(0.14, 0.11, 0.23) },
            ),
            (
                Backed,
                Node { padding: UiRect::axes(px(14), px(2)), ..fits.clone() },
                BackgroundColor(Color::NONE),
                children![(write(Label::Banked, false, 26.0, ACCENT), TextShadow { offset: Vec2::splat(2.0), color: Color::srgb(0.14, 0.11, 0.23) })],
            ),
            (
                Backed,
                Node { padding: UiRect::axes(px(14), px(2)), ..fits.clone() },
                BackgroundColor(Color::NONE),
                children![(
                    Label::Next,
                    Node { max_width: percent(100), ..default() },
                    Marked { waits: true, ..Marked::new("", Style { size: 24.0, heavy: false, color: CREAM, shadow: 2.0, center: true, wrap: true }) },
                )],
            ),
        ],
    ));
    commands.spawn((
        ChildOf(whole),
        Node { position_type: PositionType::Absolute, width: percent(100), top: percent(82), justify_content: JustifyContent::Center, ..default() },
        children![(
            Backed,
            Node { padding: UiRect::axes(px(14), px(3)), ..default() },
            BackgroundColor(Color::NONE),
            children![(Label::Tip, Marked { waits: true, ..Marked::new("", Style { size: 22.0, heavy: false, color: CREAM, shadow: 0.0, center: true, wrap: true }) })],
        )],
    ));
    commands.spawn((
        hud(),
        Node { position_type: PositionType::Absolute, left: px(28), top: px(149), ..default() },
        children![(
            // Right below the panel of the hole, and above what the others say.
            Backed,
            Node { padding: UiRect::axes(px(16), px(3)), ..default() },
            BackgroundColor(Color::NONE),
            children![write(Label::Party, true, 22.0, ACCENT)],
        )],
    ));
    commands.spawn((
        hud(),
        HelpPanel,
        panel(Node { left: px(28), bottom: px(28), max_width: percent(75), ..default() }),
        children![(Label::Help, Marked::new("", Style { size: 18.0, heavy: false, color: CREAM, shadow: 0.0, center: false, wrap: true }))],
    ));
}

/// Whether there is somebody to be told what can be done on foot. Nobody on a stool has any use for it: it would lie
/// over the cards and the reels. The controls alone don't tell, as they sit nowhere while the game plays by itself.
fn walks(watches: bool, sits: bool, at_table: bool) -> bool {
    !(watches || sits || at_table)
}

fn text(
    game: Res<Game>,
    settings: Res<Settings>,
    session: Res<Session>,
    (controls, key_names): (Res<Controls>, Res<Labels>),
    mut labels: Query<(&Label, AnyOf<(&mut Text, &mut Marked)>, &InheritedVisibility)>,
    // Nobody has to be told twice how to sprint, or that they can get out at a meet.
    (mut has_sprinted, mut told, mut last, seated): (Local<bool>, Local<u32>, Local<u32>, Res<table::Playing>),
    (mut has_walked, mut offered, warning, mulligan): (Local<bool>, Local<u32>, Res<Warning>, Res<Dj>),
    times: Res<Laps>,
) {
    let units = settings.units;
    let w = &game.world;
    let online = session.status == Status::Playing;
    let names = Names::new(&controls, &settings, &key_names);
    let confirm = names.confirm();
    let best = game.daily.map_or_else(|| settings.bests.get(Kind::of(w, game.density)), |d| settings.daily.best(d.day));
    let best = best.map(bests::seconds);
    let race = w.mode == Mode::Race;
    *has_sprinted |= w.foot.is_some_and(|f| f.act == sim::Act::Free && f.vx.hypot(f.vs) > sim::JOG * 1.2);
    *has_walked |= w.is_meet() && w.foot.is_some();
    let advice = crate::foot::prompt(&game, names, *has_sprinted, *has_walked).filter(|_| walks(game.is_watching(), controls.sits, seated.sits()));
    // In the casino that hint would lie over the signs, so it has a place further down, and goes by itself.
    let tip = advice.is_some() && w.road == Road::Casino && w.foot.is_some() && crate::foot::prompt(&game, names, true, true).is_none();
    let (tip, advice) = if tip { (advice, None) } else { (None, advice) };
    // Counted in steps of the world, as nobody reads while everything still loads.
    let steps = w.tick.saturating_sub(std::mem::replace(&mut *last, w.tick)).min(sim::TICK_RATE);
    if tip.is_some() {
        *told += steps;
        *has_sprinted |= *told > 6 * sim::TICK_RATE;
    }
    // Whoever would rather sit in their car has read it by now.
    if advice.is_some() && w.is_meet() && w.foot.is_none() {
        *offered += steps;
        *has_walked |= *offered > 15 * sim::TICK_RATE;
    }
    let advice = table::prompt(&game, &session, &settings, names).or_else(|| jobs::prompt(&game, names)).or_else(|| dj::prompt(&game, &mulligan, names)).or(advice).filter(|_| !mulligan.open);
    let whose = game.shows().map(|who| format!("{who}'s round"));
    let whose = whose.or_else(|| Some(format!("Trying {}", crate::shop::tried(settings.trial?)?)));
    // Lying in the road, and since when.
    let lying = if let Life::Dying(since) = w.life { Some(w.tick.saturating_sub(since)) } else { None };
    let replay = game.film.is_rolling();
    // Enter opens the chat in a match.
    let skip = match controls.device {
        Device::Keyboard => names.one(Action::Jump).unwrap_or(confirm.clone()),
        _ => confirm.clone(),
    };
    let skip = format!("{skip} to skip");
    let lives = LIVES.saturating_sub(w.deaths);
    let s = if lives == 1 { "life" } else { "lives" };
    let lives = if lives == 0 { "no lives left".into() } else { format!("{lives} {s} left") };
    let rolling = game.finale.is_some_and(|f| !f.is_over());
    let payout = game.finale.and_then(|f| f.payout()).unwrap_or_default();
    let lap = times.news().filter(|_| race && w.road == Road::DivotDowns);
    let near_hole = !race && COURSE_LENGTH - w.ball.pos.s < 400.0;
    let prize = match crate::legends::prize(&game, &settings) {
        Prize::Won(car) => format!("\n{} is yours! Find it in your garage", car.spec().name),
        Prize::Dead => "\nIt has to drive over the line to be yours".into(),
        _ => String::new(),
    };
    let waits = crate::card::waiting(&game, &session, names);
    let part = session.room.as_ref().and_then(|r| r.night).filter(|_| session.status == Status::Playing);
    let part = part.map_or(String::new(), |n| format!("{}   ", crate::menu::part_number(&n)));
    let helps = labels.iter().any(|(label, _, seen)| matches!(label, Label::Help) && seen.get());
    let chase = crate::getaway::announce(&game, &session, names, advice.as_deref());
    for (label, (text, marked), seen) in &mut labels {
        let new = match label {
            // Long, and hardly ever on the screen.
            Label::Help if !seen.get() => continue,
            // The list of all buttons may be this high.
            Label::Party if helps || warning.is_up() => String::new(),
            Label::Party => party_line(&game, &session),
            Label::Tip => tip.clone().unwrap_or_default(),
            Label::Message if !(game.callouts.is_up() && w.phase == Phase::Playing && w.chase.is_some_and(|c| c.ending.is_none())) && let Some([Some(text), _]) = &chase => text.clone(),
            Label::Detail if let Some([_, Some(text)]) = &chase => text.clone(),
            _ if w.putt.is_some() && let Some(text) = putts(*label, &game, settings.units, waits.as_ref(), advice.as_deref()) => text,
            Label::Speed => units.speed(w.foot.map_or(w.car.speed.abs(), |f| f.pace())),
            Label::Gear if w.foot.is_some() => "on foot".into(),
            Label::Gear if w.disabled() => "broken down".into(),
            // A belt has no gears, and feet do the reversing.
            Label::Gear if w.road.coasts() => if w.in_lee() { "in the slipstream".into() } else { "no engine".into() },
            Label::Gear if w.car.kind.is_bike() => if w.car.gear < 0 { "on foot, backwards".into() } else { String::new() },
            Label::Gear => {
                let gear = match w.car.gear {
                    ..0 => "reverse".into(),
                    0 => "neutral".into(),
                    g => format!("gear {g}"),
                };
                if controls.raw.manual { gear } else { format!("{gear}   auto") }
            }
            Label::Score => format!("{:.1}", w.score()),
            Label::Strokes if race && (w.road.coasts() || w.road == Road::DivotDowns) && online => {
                let ahead = session.remotes.iter().filter(|r| r.gone > w.road.progress(w.car.s)).count();
                let place = ["1st", "2nd", "3rd", "4th", "5th", "6th"][ahead.min(5)];
                format!("{place} of {}", session.remotes.len().max(ahead) + 1)
            }
            Label::Strokes if race => {
                let s = if w.near_misses == 1 { "" } else { "es" };
                format!("{} near miss{s}", w.near_misses)
            }
            Label::Target if whose.is_some() => whose.clone().unwrap_or_default(),
            Label::Target if online && race => lives.clone(),
            Label::Target if race => best.map_or(String::new(), |b| format!("best {b:.1}")),
            Label::Ball if race && w.road == Road::DivotDowns => {
                let (lap, laps) = sim::dirt::lap(w.car.s);
                let last = times.done.last().map_or(String::new(), |t| format!("   last {t:.2}"));
                format!("lap {lap} of {laps}{last}")
            }
            Label::Ball if race => {
                format!("finish {}", units.distance((COURSE_LENGTH - w.road.progress(w.car.s)).max(0.0)))
            }
            Label::Strokes => {
                let off = w.style_strokes().min(w.strokes);
                let style = if off > 0 { format!("  -{off} style") } else { String::new() };
                let s = if w.strokes == 1 { "" } else { "s" };
                format!("{} stroke{s}{style}   {:.1}s", w.strokes, w.clock)
            }
            Label::Target => {
                let target = w.road.par_time() + w.road.par() as f32 * STROKE_SECONDS;
                let best = best.map_or(String::new(), |b| format!("   best {b:.1}"));
                let best = if online { format!("   {lives}") } else { best };
                format!("par {}   target {target:.0}{best}", w.road.par())
            }
            Label::Style => format!("{} style", crate::finale::thousands((w.style + game.purse.total()).round() as u32)),
            Label::Combo => format!("x{} {}", w.combo, game.chain.name()),
            Label::Ball => format!(
                "ball {}   hole {}",
                units.distance((w.ball.pos.s - w.car.s).abs()),
                units.distance((COURSE_LENGTH - w.ball.pos.s).max(0.0))
            ),
            Label::Message => match w.phase {
                _ if game.paused => "PAUSED".into(),
                Phase::Ready(_) if game.intro().is_some() => game.daily.map_or(crate::menu::pages::world_name(w), |d| d.card.name).to_uppercase(),
                Phase::Ready(left) => format!("{:.0}", left.ceil()),
                Phase::Done if race => "FINISH!".into(),
                Phase::Done => "IN THE HOLE!".into(),
                Phase::Playing if replay => "REPLAY".into(),
                // Keeps the place free for `callouts`, so that what goes under it does.
                Phase::Playing if game.callouts.is_up() => " ".into(),
                Phase::Playing if welcomes(w) => w.road.name().to_uppercase(),
                Phase::Playing if w.is_ghost() => {
                    w.haunting_left().map_or(String::new(), |left| format!("{:.0}", left.ceil()))
                }
                Phase::Playing if let Some((text, _)) = &lap => (*text).into(),
                Phase::Playing => String::new(),
            },
            Label::Detail => match w.phase {
                _ if game.paused => "Click the window to keep playing".into(),
                Phase::Ready(_) if game.intro().is_none() && crate::hexed::is_up(&game) => String::new(),
                // Said again right before it starts, when everybody looks.
                Phase::Ready(_) if game.intro().is_none() && let Some(silly) = game.silly => silly.rule.text().into(),
                Phase::Ready(_) if game.intro().is_some() && let Some(d) = game.daily => {
                    let what = if race { "Race".into() } else { format!("Golf   par {}", w.road.par()) };
                    let counts = if game.week.is_some() && settings.shown != identity::boards::Shown::Off { "for this week's leaderboards" } else { "just for fun" };
                    let (road, length, car) = (w.road.name(), units.course(COURSE_LENGTH), w.car.kind.spec().name);
                    format!("{road}   {what}   {length}   {car}\n{}\nToday's drive, {counts}\n{confirm} to skip", d.card.line)
                }
                Phase::Ready(_) if game.intro().is_some() && w.is_cut_up() => {
                    let steps = if game.evening == protocol::Evening::Part { protocol::PARTY_CUT_UP } else { protocol::CUT_UP };
                    format!("{part}{} minutes   {}", steps / 60 / sim::TICK_RATE, w.car.kind.spec().name)
                }
                Phase::Ready(_) if game.intro().is_some() && w.road.coasts() => {
                    let what = if race { String::new() } else { format!("golf, par {}   ", w.road.par()) };
                    format!("{part}{what}{}   {}", units.course(COURSE_LENGTH), w.car.kind.spec().name)
                }
                Phase::Ready(_) if game.intro().is_some() => {
                    let length = units.course(COURSE_LENGTH);
                    if w.putt.is_some() {
                        let skip = if online { String::new() } else { format!("\n{confirm} to skip") };
                        let (first, end) = game.holes();
                        let which = if end - first == sim::putt::HOLES { format!("nine holes, par {}", w.road.par()) } else { format!("holes {} to {end}", first + 1) };
                        format!("{part}Mini golf   {which}   {}{skip}", w.car.kind.spec().name)
                    } else {
                    let what = if race { "Race".into() } else { format!("Golf   par {}", w.road.par()) };
                    let skip = if online { String::new() } else { format!("\n{confirm} to skip") };
                    let counts = match game.week {
                        _ if online => "",
                        Some(_) => "\nFor this week's leaderboards",
                        _ => "\nJust for fun, not for the leaderboards",
                    };
                    format!("{part}{what}   {length}   {}{counts}{skip}", w.car.kind.spec().name)
                    }
                }
                Phase::Ready(_) if whose.is_some() => whose.clone().unwrap_or_default(),
                Phase::Ready(_) if w.is_cut_up() => "One crash ends a run. The best one wins".into(),
                Phase::Ready(_) if race && w.road == Road::DivotDowns => "Three laps. First over the line wins".into(),
                Phase::Ready(_) if race => "First to the end of the road".into(),
                Phase::Done if race && w.road == Road::DivotDowns && let Some(best) = times.best() => format!("{:.1} seconds, best lap {best:.2}{prize}", w.clock),
                Phase::Done if race => format!("{:.1} seconds{prize}", w.clock),
                Phase::Ready(_) => "Hit the ball down the road".into(),
                Phase::Done => format!(
                    "{:.1}s  +  {} strokes ({})  =  {:.1}{prize}",
                    w.clock,
                    w.net_strokes(),
                    against_par(w.net_strokes(), w.road.par()),
                    w.score()
                ),
                Phase::Playing if replay => skip.clone(),
                Phase::Playing if lying.is_some_and(|t| t > SKIP_AFTER) => {
                    if online && !w.is_out() { format!("{lives}\n{skip}") } else { skip.clone() }
                }
                Phase::Playing if lying.is_some() && online && !w.is_out() => lives.clone(),
                Phase::Playing if lying.is_some() => String::new(),
                Phase::Playing if advice.is_some() => advice.clone().unwrap_or_default(),
                Phase::Playing if welcomes(w) => welcome(w.road, settings.cards).into(),
                Phase::Playing if let Some((_, text)) = &lap => text.clone(),
                Phase::Playing if near_hole => {
                    format!("Keep the ball under {} at the hole", units.speed(HOLE_MAX_SPEED))
                }
                Phase::Playing if !race && w.car.s > w.ball.pos.s + 12.0 => {
                    "The ball is behind you".into()
                }
                Phase::Playing if w.car.launch > 0.0 && w.car.speed < 1.0 => {
                    format!("LAUNCH {:.0}%", w.car.launch * 100.0)
                }
                Phase::Playing => String::new(),
            },
            // The card has the middle of the screen, so there is one line for all of it.
            Label::Payout | Label::PaidFor if w.putt.is_some() => String::new(),
            Label::Banked if w.putt.is_some() => if payout[0].is_empty() { String::new() } else { format!("{}    {}", payout[0], payout[1]) },
            Label::Payout => payout[0].clone(),
            Label::PaidFor => payout[1].clone(),
            Label::Banked => payout[2].clone(),
            // Alone there are buttons: see `results`.
            Label::Next if !rolling && online => crate::card::rest(&game, &session, names).unwrap_or_default(),
            Label::Next => String::new(),
            Label::Help => help(names, &game, online, controls.wheel.device.as_deref()),
        };
        if let Some(mut text) = text.filter(|t| t.0 != new) {
            text.0 = new;
        } else if let Some(mut marked) = marked.filter(|m| m.text != new) {
            marked.text = new;
        }
    }
}

/// A meet says where one is while one already drives.
fn welcomes(w: &sim::World) -> bool {
    w.is_meet() && w.clock < crate::foot::WELCOME
}

/// What there is to do at each of them.
fn welcome(road: Road, cards: bool) -> &'static str {
    match road {
        Road::Casino if cards => "Park and walk in. Cards and slots, only ever for style points",
        Road::Casino => "Park, walk in and have a look around",
        _ => "Show your car, turn circles, say hello. Phil at the doors has a job a day",
    }
}

/// What is different in mini golf.
fn putts(label: Label, game: &Game, units: crate::settings::Units, waits: Option<&[String; 2]>, advice: Option<&str>) -> Option<String> {
    let w = &game.world;
    let round = w.putt.as_ref()?;
    let (map, strokes) = (round.map(), round.card[round.hole]);
    // An evening plays only some of the nine.
    let (first, end) = game.holes();
    let all = end - first == sim::putt::HOLES;
    let holes = first.min(round.hole)..round.hole + usize::from(round.done);
    let par: u32 = sim::putt::holes()[holes.clone()].iter().map(|h| h.par).sum();
    let total: u32 = round.card[holes.clone()].iter().sum();
    let playing = w.phase == Phase::Playing && !game.film.is_rolling() && !game.paused;
    let quiet = playing && !game.callouts.is_up();
    // The first seconds of a hole say what it is about.
    let fresh = round.ticks(w.tick) < 7 * sim::TICK_RATE && strokes == 0;
    Some(match label {
        Label::Score => format!("HOLE {}", round.hole + 1),
        Label::Strokes => {
            let s = if strokes == 1 { "" } else { "s" };
            format!("{strokes} stroke{s}   par {}", map.par)
        }
        Label::Target if game.shows().is_none() => match holes.len() {
            0 => map.name.into(),
            _ => format!("{total} so far, {}", crate::card::against_par(total, par)),
        },
        Label::Ball if round.done => "in the hole".into(),
        Label::Ball => {
            let from = w.foot.map_or((w.car.x, w.car.s), |f| (f.x, f.s));
            let ball = (w.ball.pos.x - from.0).hypot(w.ball.pos.s - from.1);
            let cup = (w.ball.pos.x - map.cup.0).hypot(w.ball.pos.s - map.cup.1);
            format!("ball {}   cup {}", units.distance(ball), units.distance(cup))
        }
        Label::Message if quiet && let Some([say, _]) = waits => say.clone(),
        Label::Message if w.phase == Phase::Done && !game.paused => match w.is_guided() {
            true => waits.map_or(if all { "ALL NINE!" } else { "ALL IN!" }.into(), |[say, _]| say.clone()),
            false => format!("{} STROKES", round.total()),
        },
        Label::Detail if (playing || w.phase == Phase::Done) && let Some([_, text]) = waits => text.clone(),
        Label::Detail if w.phase == Phase::Done && !game.paused => {
            let time = round.spent / sim::TICK_RATE;
            format!("{} in {}:{:02}", crate::card::against_par(round.total(), sim::putt::par()), time / 60, time % 60)
        }
        Label::Detail if matches!(w.phase, Phase::Ready(_)) && game.intro().is_none() && !game.paused => match game.silly {
            Some(_) if crate::hexed::is_up(game) => String::new(),
            Some(silly) => silly.rule.text().into(),
            None if all => "Nine holes. Fewest strokes wins".into(),
            None => format!("Holes {} to {end}. Fewest strokes win", first + 1),
        },
        Label::Detail if playing && !matches!(w.life, Life::Dying(_)) => match advice {
            Some(advice) => advice.into(),
            // At the first one there is a board that says it, right beside the name.
            None if fresh && round.hole > 0 => crate::palace::hint(map, units),
            None if strokes + 1 == sim::putt::MOST_STROKES && !round.done => "One stroke left on this hole".into(),
            None => String::new(),
        },
        _ => return None,
    })
}

#[allow(clippy::type_complexity)]
fn back(
    (texts, marked): (Query<&Text>, Query<&Marked>),
    around: Query<&BackgroundColor, Without<Backed>>,
    mut backs: Query<(&Children, &ChildOf, &mut BackgroundColor), With<Backed>>,
) {
    for (inside, parent, mut color) in &mut backs {
        let says = texts.iter_many(inside).flatten().any(|t| !t.is_empty()) || marked.iter_many(inside).flatten().any(|m| !m.text.is_empty());
        // One sheet is enough where all of the announcement lies on one.
        let bare = around.get(parent.0).is_ok_and(|c| c.0.alpha() == 0.0);
        let new = if says && bare { PANEL } else { Color::NONE };
        color.set_if_neq(BackgroundColor(new));
    }
}

/// Turns the arrows to where the ball and the cup are, straight up for straight ahead.
fn arrows(game: Res<Game>, mut arrows: Query<(&Arrow, &mut Node, &mut UiTransform)>) {
    let w = &game.world;
    let round = w.putt.as_ref().filter(|round| !round.done);
    for (arrow, mut node, mut turn) in &mut arrows {
        let display = if round.is_some() { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        let Some(round) = round else { continue };
        let to = match arrow {
            Arrow::Ball => (w.ball.pos.x, w.ball.pos.s),
            Arrow::Cup => round.map().cup,
        };
        let (x, s, yaw) = w.foot.map_or((w.car.x, w.car.s, w.car.heading()), |f| (f.x, f.s, f.yaw));
        // As it is drawn, it points up and to the right.
        let angle = (to.0 - x).atan2(to.1 - s) - yaw - std::f32::consts::FRAC_PI_4;
        turn.set_if_neq(UiTransform::from_rotation(Rot2::radians(angle)));
    }
}

/// Which event of Party Night this is, and what is different about it.
fn party_line(game: &Game, session: &Session) -> String {
    let night = session.room.as_ref().and_then(|r| r.night).filter(|_| session.status == Status::Playing);
    let Some(night) = night else { return String::new() };
    let event = crate::menu::part_number(&night);
    match game.silly {
        Some(_) if crate::hexed::is_up(game) => event,
        Some(silly) => format!("{event}   {}", silly.rule.name()),
        None if night.is_last() => format!("{event}   Double points"),
        None => event,
    }
}

/// Every button of whatever the player holds, and how things are set.
fn help(names: Names, game: &Game, online: bool, wheel: Option<&str>) -> String {
    let (device, settings) = (names.device, names.settings);
    let phrase = |a: &Action| matches!(a, Action::Phrase(_));
    let putts = game.world.putt.is_some();
    let bike = game.world.car.kind.is_bike();
    let shown = |a: &Action| match a.group() {
        _ if *a == Action::Card => putts,
        _ if game.daily.is_some() && *a == Action::Car => false,
        _ if *a == Action::Look => bike && !putts && settings.rider_stick,
        _ if matches!(a, Action::Trick | Action::LeanBack | Action::LeanAhead) => bike && !putts,
        // Down the hill there is only the wheel and the brakes.
        _ if game.world.road.coasts() && matches!(a, Action::Gas | Action::Boost | Action::GearDown | Action::GearUp) => false,
        // Bikes have neither, and tricks are on the same buttons.
        _ if matches!(a, Action::GearDown | Action::GearUp | Action::Siren) && bike => false,
        _ if (putts || game.world.road.coasts() || game.world.is_cut_up() || game.world.is_meet() || game.world.chase.is_some()) && *a == Action::NewBall => false,
        _ if *a == Action::Car && game.world.is_meet() => true,
        Group::Others => online,
        Group::Alone => !online,
        _ => true,
    };
    let all = Action::ALL.into_iter().filter(|a| a.is_on(device) && shown(a) && !phrase(a));
    let mut items: Vec<String> =
        all.filter_map(|a| Some(format!("{} {}", names.all(device, a)?, a.name(device)))).collect();
    let phrases: Vec<_> = Action::ALL.into_iter().filter(|a| phrase(a) && online).filter_map(|a| names.one(a)).collect();
    if !phrases.is_empty() {
        items.push(format!("{} Quick phrases", phrases.join(" ")));
    }
    if bike && !putts && device == Device::Keyboard {
        items.push(format!("{} and pull to lean", mark(Look::LeftMouse, "Left mouse button")));
    }
    if bike && !putts && device == Device::Gamepad {
        let right = settings.bound(device, Action::Right).iter().flatten().any(|p| matches!(p, crate::binds::Press::Axis(2 | 3, _)));
        items.push(format!("{} Lean back or ahead", mark(Look::Stick, if right { "Right stick" } else { "Left stick" })));
    }
    items.push(match device {
        Device::Keyboard => format!("{} Look around", mark(Look::RightMouse, "Right mouse button")),
        Device::Gamepad => {
            let right = settings.bound(device, Action::Right).iter().flatten().any(|p| matches!(p, crate::binds::Press::Axis(2 | 3, _)));
            let stick = mark(Look::Stick, if right { "Left stick" } else { "Right stick" });
            format!("{stick} {}", if bike && !putts && settings.rider_stick { "Move your weight" } else { "Look around" })
        }
        Device::Wheel => format!("{}: strength {:.0}%", wheel.unwrap_or("No wheel"), settings.wheel_strength * 100.0),
    });
    items.push(format!("{} Menu", names.menu()));
    let mut text = items.chunks(3).map(|c| c.join("      ")).collect::<Vec<_>>().join("\n");
    if !online {
        let mode = if game.mode == Mode::Race { "Race" } else { "Golf" };
        let traffic = if putts { "\nMini golf".into() } else if game.world.is_cut_up() { "\nCut Up".into() } else if game.world.is_meet() { "\nCar Meet".into() } else if game.world.chase.is_some() { "\nGetaway".into() } else if game.world.road.coasts() { "\nDownhill".into() } else { format!("\n{mode}, traffic: {}", SPACINGS[game.density].1) };
        text += &format!("{traffic}{}", if game.bot { ", the bot drives" } else { "" });
    }
    text
}

fn bars(
    game: Res<Game>,
    mut bars: Query<(&Bar, &mut Node, &ChildOf), Without<Pin>>,
    mut frames: Query<(&mut Visibility, &mut Node), (Without<Bar>, Without<Pin>)>,
    mut pins: Query<(&Pin, &mut Node), Without<Bar>>,
) {
    let w = &game.world;
    // Without an engine there is nothing to read off them.
    let idle = |bar: &Bar| match bar {
        Bar::Revs | Bar::Boost => w.road.coasts(),
        // It fills up towards a stroke less, which there is only in golf.
        Bar::Style => w.mode == Mode::Race || w.putt.is_some(),
        Bar::Combo => false,
    };
    for (bar, mut node, frame) in &mut bars {
        if !matches!(bar, Bar::Combo)
            && let Ok((mut seen, mut frame)) = frames.get_mut(frame.0)
        {
            seen.set_if_neq(if idle(bar) { Visibility::Hidden } else { Visibility::Inherited });
            // Nothing is below it, so its panel gets lower.
            let display = if matches!(bar, Bar::Style) && idle(bar) { Display::None } else { Display::Flex };
            if frame.display != display {
                frame.display = display;
            }
        }
        let v = match bar {
            Bar::Boost => w.boost,
            Bar::Revs => w.car.revs,
            Bar::Style if idle(bar) => 0.0,
            Bar::Style if w.style_strokes() >= MAX_STYLE_STROKES => 1.0,
            Bar::Style => (w.style / STYLE_PER_STROKE).fract(),
            Bar::Combo => w.combo_left / COMBO_SECONDS,
        };
        // Any change makes the whole page get laid out again, so only steps that can be seen.
        let width = percent((v.clamp(0.0, 1.0) * 250.0).round() * 0.4);
        if node.width != width {
            node.width = width;
        }
    }
    for (pin, mut node) in &mut pins {
        let s = match pin {
            Pin::Car => w.road.progress(w.car.s),
            // Hidden behind the car's pin in a race.
            Pin::Ball if w.mode == Mode::Race => w.road.progress(w.car.s),
            Pin::Ball => w.ball.pos.s,
        };
        let left = percent(((s / COURSE_LENGTH).clamp(0.0, 1.0) * 1250.0).round() * 0.08);
        if node.left != left {
            node.left = left;
        }
    }
}

/// Seconds of standing about at a meet until the dials leave, and how long they take for it.
const RESTED: f32 = 2.5;
const LEAVES: f32 = 0.35;

/// Whoever stands about at a meet looks at cars, not at dials: they slide out of the picture until there is something to
/// tell again.
fn rest(game: Res<Game>, time: Res<Time>, mut quiet: Local<f32>, mut away: Local<f32>, mut dials: Single<&mut UiTransform, With<Speedometer>>) {
    let w = &game.world;
    let still = w.foot.is_some() || w.car.speed.abs() < 0.5 && w.car.revs < 0.3 && !w.disabled();
    *quiet = if w.is_meet() && still && w.boost > 0.99 { *quiet + time.delta_secs() } else { 0.0 };
    let (to, step) = (f32::from(*quiet > RESTED), time.delta_secs() / LEAVES);
    *away += (to - *away).clamp(-step, step);
    let ease = *away * *away * (3.0 - 2.0 * *away);
    // As wide as they are, with the gap beside them.
    let place = UiTransform::from_translation(Val2::px(ease * 390.0, 0.0));
    dials.set_if_neq(place);
}

/// Nobody is in a hurry in the casino or at a table.
pub fn minds_the_car(w: &sim::World, playing: &table::Playing) -> bool {
    let inside = w.road == sim::Road::Casino && w.foot.is_some_and(|f| f.s > sim::casino::FRONT);
    !inside && !playing.sits()
}

fn visibility(
    menu: Res<Menu>,
    game: Res<Game>,
    mut hud: Single<&mut Visibility, With<Hud>>,
    mut dials: Single<&mut Visibility, (With<Dials>, Without<Hud>)>,
    mut speed: Single<&mut Visibility, (With<Speedometer>, Without<Dials>, Without<Hud>)>,
    playing: Res<table::Playing>,
    mut bars: Query<&mut Node, With<Letterbox>>,
    announcement: Single<(&mut Node, &mut BackgroundColor), (With<Announcement>, Without<Letterbox>)>,
    mut strips: Query<&mut Node, (With<Strip>, Without<Announcement>, Without<Letterbox>)>,
    card: Res<crate::card::Up>,
) {
    let (mut announcement, mut plate) = announcement.into_inner();
    let putts = game.world.putt.is_some();
    for mut node in &mut strips {
        let display = if putts { Display::None } else { Display::Flex };
        if node.display != display {
            node.display = display;
        }
    }
    let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    hud.set_if_neq(show(!menu.open && !game.onlooker));
    speed.set_if_neq(show(minds_the_car(&game.world, &playing)));
    let ending = game.ending();
    dials.set_if_neq(show(game.wreck.is_none() && game.intro().is_none() && ending.is_none() && !game.film.is_rolling()));
    // Slides away in the last moments, as the camera settles behind the car.
    let share = game.intro().map_or(0.0, |left| (left / 0.6).min(1.0));
    let share = ending.map_or(share, |f| (f.age / 0.3).min(1.0));
    let share = if game.film.is_rolling() { 1.0 } else { share };
    // Lower down, where it doesn't cover the cars, or beside the driver at the end.
    // The card of mini golf takes all of the middle.
    let carded = card.0 && game.world.phase == Phase::Done;
    let beside = ending.is_some() && !carded;
    // Everywhere else the card of `results` says it all.
    let told = ending.is_some() && !putts;
    // What there is to do in Getaway, and how it went, has to be read at once.
    let plain = !beside && !told && game.world.chase.is_some_and(|c| c.ending.is_some() || game.intro().is_some());
    let place = Node {
        left: percent(if beside { 57.0 } else if plain { 21.0 } else { 0.0 }),
        width: percent(if beside { 39.0 } else if plain { 58.0 } else { 100.0 }),
        padding: UiRect::vertical(px(if beside || plain { 14.0 } else { 0.0 })),
        display: if card.0 && !carded || told || game.wreck.is_some() && !game.paused { Display::None } else { Display::Flex },
        top: percent(match ending {
            _ if carded => 5.0,
            Some(_) => 24.0,
            // Out of the middle, where it happens.
            None if game.film.is_rolling() => 71.0,
            None if share > 0.0 => 63.0,
            None => 20.0,
        }),
        ..announcement.clone()
    };
    announcement.set_if_neq(place);
    plate.set_if_neq(BackgroundColor(if beside || plain { PANEL } else { Color::NONE }));
    let height = percent(share * 11.0);
    for mut bar in &mut bars {
        if bar.height != height {
            bar.height = height;
        }
    }
}

fn panels(
    game: Res<Game>,
    controls: Res<Controls>,
    mut pinned: Local<bool>,
    mut help: Single<&mut Visibility, (With<HelpPanel>, Without<ComboPanel>, Without<StylePanel>)>,
    combo: Single<(&mut Visibility, &mut Node), (With<ComboPanel>, Without<StylePanel>)>,
    mut style: Single<&mut Visibility, With<StylePanel>>,
    mut ordinary: Query<&mut Visibility, (With<Ordinary>, Without<HelpPanel>, Without<ComboPanel>, Without<StylePanel>)>,
) {
    if controls.newly(Action::Help) && !game.hands_off {
        *pinned = !*pinned;
    }
    let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    // Only when asked for. The settings list every button.
    help.set_if_neq(show(*pinned));
    let endless = game.world.is_cut_up() || game.world.is_meet() || game.world.chase.is_some();
    // In Getaway everybody's points are there. The style is on the card at the end.
    let chase = game.world.chase.is_some();
    // Cut Up counts in a way of its own, and mini golf is quiet between two holes.
    style.set_if_neq(show(!chase && !game.world.is_cut_up() && !game.world.is_meet() && (game.world.putt.is_none() || game.purse.total() > 0.0)));
    let (mut combo, mut place) = combo.into_inner();
    combo.set_if_neq(show(game.world.combo > 1 && !game.world.is_cut_up()));
    // Below the points of four.
    let top = px(if chase { 222 } else { 120 });
    if place.top != top {
        place.top = top;
    }
    ordinary.iter_mut().for_each(|mut v| _ = v.set_if_neq(show(!endless)));
}
