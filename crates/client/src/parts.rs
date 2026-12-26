//! The part diagram next to the speed: the car from above, with what is broken lit up. It is
//! only there while something is that can be felt, while standing outside, and for a moment
//! after every hit. `diagram.rs` draws it. See `sim::Damage`.

use std::sync::Arc;

use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
    text::FontSize,
};
use sim::{Damage, Part};

use crate::{
    Game,
    clips::Told,
    diagram::{self, Plan, Sheet, bit},
    hud::{self, CREAM, PANEL},
    lot::{casino::table, rooftop::tee},
    scene::{Draw, PlayerCar},
    wear::Whole,
};

/// Broken. Not red, which is for tail lights.
const BROKEN: Color = Color::srgb(0.88, 0.45, 0.24);
/// Seconds that it stays after a hit that only left a dent, and that a part jumps for.
const NOTICE: f32 = 2.6;
const PUNCH: f32 = 0.38;
/// The picture shows a repair in this many steps.
const STEPS: f32 = 24.0;

#[derive(Component)]
struct Diagram;
#[derive(Component)]
struct Trouble;

/// The pictures that lie on each other.
#[derive(Component, Clone, Copy, PartialEq)]
enum Layer {
    Car,
    /// Everything that keeps the car from driving well, bright, coming and going.
    Pulse,
    /// What was just hit or mended, larger and gone at once.
    Punch,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, show.after(Draw).in_set(Told));
}

pub fn spawn(commands: &mut Commands, parent: Entity, font: Handle<Font>) {
    let node = Node {
        position_type: PositionType::Absolute,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        padding: UiRect::axes(px(8), px(8)),
        border: UiRect::left(px(6)),
        // Above the speed.
        right: px(28),
        bottom: px(28 + 204 + 14),
        width: px(196),
        ..default()
    };
    let words = TextFont { font: font.into(), font_size: FontSize::Px(19.0), ..default() };
    commands
        .spawn((ChildOf(parent), Diagram, node, BackgroundColor(PANEL), BorderColor::all(BROKEN), Visibility::Hidden))
        .with_children(|panel| {
            let size = diagram::SIZE;
            panel.spawn(Node { width: px(size.x), height: px(size.y), ..default() }).with_children(|car| {
                for layer in [Layer::Car, Layer::Pulse, Layer::Punch] {
                    let place = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
                    let clear = ImageNode { color: Color::NONE, ..default() };
                    car.spawn((layer, place, clear, UiTransform::default()));
                }
            });
            let place = Node { margin: UiRect::top(px(4)), ..default() };
            panel.spawn((Trouble, Text::new(""), words, TextColor(CREAM), TextLayout::justify(Justify::Center), place));
        });
}

/// What is wrong with a part, in a word or two.
fn trouble(part: Part, damage: &Damage) -> &'static str {
    let broken = damage.step(part) >= 2;
    match part {
        Part::Engine if damage.level(part) >= sim::WORST => "Engine dead",
        Part::Engine if broken => "Engine failing",
        Part::Engine => "Engine rough",
        Part::Drivetrain if broken => "Gears missing",
        Part::Drivetrain => "Gears slipping",
        Part::Steering if broken => "Steering bent",
        Part::Steering => "Steering loose",
        _ if part.is_tire() && broken => "Flat tire",
        _ if part.is_tire() => "Tire losing air",
        _ => "Bodywork",
    }
}

/// What to write under it: the worst, and how much else there is.
fn summary(damage: &Damage) -> String {
    let hurt = || Part::ALL.into_iter().filter(|p| !p.is_panel() && damage.step(*p) > 0);
    let Some(worst) = hurt().max_by_key(|p| damage.level(*p)) else {
        return trouble(Part::Nose, damage).into();
    };
    match hurt().count() {
        1 => trouble(worst, damage).into(),
        n => format!("{}  +{}", trouble(worst, damage), n - 1),
    }
}

/// What the pictures are made from.
#[derive(Clone, Copy, PartialEq)]
struct Look {
    damage: Damage,
    /// The part somebody works on, and how many of `STEPS` are done.
    mending: Option<(Part, u8)>,
}

/// Pictures that are being drawn: the car, what pulses, and what jumps with where that is.
struct Drawn {
    car: Vec<u8>,
    pulse: Option<Vec<u8>>,
    punch: Option<(Vec<u8>, Vec2)>,
}

#[derive(Default)]
struct Studio {
    /// Whose plan it is. It is drawn when something first breaks.
    of: Option<Entity>,
    plan: Option<Arc<Plan>>,
    planning: Option<Task<Plan>>,
    /// What is on the page or on its way there.
    look: Option<Look>,
    work: Option<Task<Drawn>>,
    before: Damage,
    mending: Option<Part>,
    /// Parts that were hit or mended since the last picture.
    news: u16,
    /// Seconds left of the notice, of the punch, and where that comes from.
    notice: f32,
    punch: f32,
    from: Vec2,
    pulses: bool,
    /// The first picture of this trouble is there.
    ready: bool,
    clock: f32,
}

fn show(
    game: Res<Game>,
    time: Res<Time<Real>>,
    cars: Query<(Entity, &Whole), With<PlayerCar>>,
    mut images: ResMut<Assets<Image>>,
    mut diagram: Single<&mut Visibility, With<Diagram>>,
    mut words: Single<&mut Text, With<Trouble>>,
    mut layers: Query<(&Layer, &mut ImageNode, &mut UiTransform)>,
    (playing, golfer): (Res<table::Playing>, Res<tee::Golfer>),
    mut s: Local<Studio>,
) {
    let (w, s) = (&game.world, &mut *s);
    let damage = w.car.damage;
    if damage.is_whole() && s.before.is_whole() && s.punch <= 0.0 && s.notice <= 0.0 {
        // Nearly always. A new round begins with a new picture.
        diagram.set_if_neq(Visibility::Hidden);
        (s.look, s.work, s.news, s.ready) = (None, None, 0, false);
        let car = cars.single().ok().map(|c| c.0);
        if s.of != car {
            *s = Studio { of: car, ..default() };
        }
        return;
    }
    let Ok((car, whole)) = cars.single() else { return };
    if s.of != Some(car) {
        *s = Studio { of: Some(car), before: damage, ..default() };
    }
    let dt = if game.paused { 0.0 } else { time.delta_secs().min(0.05) };
    (s.clock, s.notice, s.punch) = (s.clock + dt, (s.notice - dt).max(0.0), (s.punch - dt).max(0.0));
    // What was mended jumps as well, for joy. A new round mends everything too, but that is no news.
    let mended = std::mem::replace(&mut s.mending, w.mending);
    for part in Part::ALL {
        let (was, is) = (s.before.step(part), damage.step(part));
        if is > 0 && damage.level(part) > s.before.level(part) || is == 0 && was > 0 && mended == Some(part) {
            s.news |= bit(part);
            s.notice = NOTICE;
        }
    }
    s.before = damage;

    let on = w.life == sim::Life::Alive
        && hud::minds_the_car(w, &playing, &golfer)
        && (s.notice > 0.0 || damage.needs_work() && (damage.needs_mechanic() || w.foot.is_some()));
    let mending = w.mending.filter(|_| w.fixing > 0.0).map(|part| (part, (w.fixing * STEPS) as u8));
    let look = Look { damage, mending };

    if let Some(plan) = s.planning.as_mut().and_then(|task| block_on(poll_once(task))) {
        (s.plan, s.planning) = (Some(Arc::new(plan)), None);
    }
    if s.plan.is_none() && s.planning.is_none() {
        let (kind, whole) = (w.car.kind, whole.0.clone());
        s.planning = Some(AsyncComputeTaskPool::get().spawn(async move { Plan::new(kind, &whole) }));
    }
    if let Some(done) = s.work.as_mut().and_then(|task| block_on(poll_once(task))) {
        s.work = None;
        let (punch, from) = done.punch.unzip();
        s.punch = if punch.is_some() { PUNCH } else { s.punch };
        let mut pictures = [Some(done.car), done.pulse, punch];
        for (layer, mut node, _) in &mut layers {
            let picture = pictures[*layer as usize].take();
            if *layer == Layer::Punch {
                // It grows out of its own middle and not out of that of the car.
                let Some(from) = from else { continue };
                s.from = from - diagram::SIZE / 2.0;
            }
            node.color = if *layer == Layer::Car { Color::WHITE } else { Color::NONE };
            if let Some(data) = picture {
                node.image = images.add(diagram::image(data));
                s.pulses |= *layer == Layer::Pulse;
            } else if *layer == Layer::Pulse {
                s.pulses = false;
            }
        }
        words.0 = summary(&damage);
        s.ready = true;
    }
    if let Some(plan) = s.plan.as_ref().filter(|_| s.work.is_none() && s.look != Some(look)) {
        let (plan, news) = (plan.clone(), std::mem::take(&mut s.news));
        s.look = Some(look);
        s.work = Some(AsyncComputeTaskPool::get().spawn(async move { draw(&plan, look, news) }));
    }
    diagram.set_if_neq(if on && s.ready { Visibility::Inherited } else { Visibility::Hidden });
    if !on {
        return;
    }
    for (layer, mut node, mut place) in &mut layers {
        match layer {
            Layer::Car => {}
            Layer::Pulse => {
                // Like a heart, and twice as fast when the car won't go at all.
                let speed = if damage.is_stuck() { 9.0 } else { 5.0 };
                let beat = (s.clock * speed).sin().max(0.0).powi(2);
                let color = Color::WHITE.with_alpha(if s.pulses && s.punch <= 0.0 { beat * 0.42 } else { 0.0 });
                if node.color != color {
                    node.color = color;
                }
            }
            Layer::Punch => {
                let left = s.punch / PUNCH;
                let color = Color::WHITE.with_alpha(left.powf(0.7) * 0.95);
                if node.color != color {
                    node.color = color;
                    let scale = 1.0 + 0.55 * left * left;
                    let back = s.from * (1.0 - scale);
                    *place = UiTransform { translation: Val2::px(back.x, back.y), scale: Vec2::splat(scale), ..default() };
                }
            }
        }
    }
}

fn draw(plan: &Plan, look: Look, news: u16) -> Drawn {
    let Look { damage, mending } = look;
    let mending = mending.map(|(part, done)| (part, f32::from(done) / STEPS));
    let sheet = Sheet { damage, mending, only: None };
    let only = |parts: u16| (parts != 0).then(|| diagram::draw(plan, &Sheet { only: Some(parts), ..sheet }));
    let bad = Part::ALL.into_iter().filter(|p| !p.is_panel() && damage.step(*p) >= 2);
    let hit = || Part::ALL.into_iter().filter(|p| news & bit(*p) != 0);
    let middle = hit().map(|p| plan.place(p)).sum::<Vec2>() / hit().count().max(1) as f32;
    Drawn {
        car: diagram::draw(plan, &sheet),
        pulse: only(bad.fold(0, |all, p| all | bit(p))),
        punch: only(news).map(|data| (data, middle)),
    }
}
