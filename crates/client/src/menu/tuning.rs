//! The page about what a car is on and how it stands: how high, and how far its wheels lean in. All of it is free, and each
//! car remembers its own. Only the tires change how it drives, see `sim::Tires`. What a car has room for is in
//! `crate::tuning`.

use bevy::prelude::*;
use sim::{CarKind, Tires};

use super::{
    Ctx, Id, Layer, Menu,
    pages::{View, among, heading, sort},
    ui::{El, Rows, bold, column, line, medium, panel, spring},
};
use crate::{
    audio::UiSound,
    hud::{ACCENT, CREAM, DIM, EMPTY, PANEL},
    preview::{self, Mark},
    settings::Settings,
    tread::Topic,
    tuning::{Sits, Tune, fit, tires},
};

const HEIGHTS: [&str; 4] = ["Stock", "Low", "Slammed", "Lifted"];
const CAMBERS: [&str; 3] = ["Stock", "Some", "Lots"];

impl Menu {
    /// What the picture is about while the page about tuning is open.
    pub fn tunes(&self, settings: &Settings) -> Option<Topic> {
        let open = self.layers.last().is_some_and(|(layer, _)| *layer == Layer::Tuning) && self.board.is_none();
        let car = self.car(settings).0;
        open.then(|| match self.topic {
            // There is nothing to say about a motorcycle, so it is all in the picture.
            _ if fit(car).is_none() => Topic::Height,
            Topic::Height if !lowers(car) => Topic::Camber,
            topic => topic,
        })
    }
}

/// Whether it can sit lower than it came from the factory.
fn lowers(car: CarKind) -> bool {
    fit(car).is_some_and(|f| f.slam > 0.0)
}

/// The heights there are for it.
fn heights(car: CarKind) -> &'static [&'static str] {
    &HEIGHTS[..if Tune::lifts(car) { 4 } else { 3 }]
}

impl Ctx<'_> {
    fn tuned(&mut self, tune: Tune) {
        let car = self.menu.car(&self.settings).0;
        let wear = self.settings.looks.of(car).tuned(tune);
        self.settings.looks.put(car, wear);
    }

    /// The next kind of tires, height, or way for the wheels to lean.
    pub(super) fn tune(&mut self, id: Id, by: i32) {
        let car = self.menu.car(&self.settings).0;
        let mut tune = self.settings.looks.of(car).tune();
        let (it, all) = match id {
            Id::Tires => (&mut tune.tires, Tires::ALL.len()),
            Id::Height => (&mut tune.height, heights(car).len()),
            _ => (&mut tune.camber, CAMBERS.len()),
        };
        *it = (i32::from(*it) + by).rem_euclid(all as i32) as u8;
        self.tuned(tune);
    }

    /// As it came from the factory. There is nothing to undo then, so the focus goes back to the top.
    pub(super) fn stock(&mut self) {
        self.tuned(Tune::default());
        self.menu.focus = None;
        self.sounds.write(UiSound::Confirm);
    }
}

/// The row that leads here, with how the car stands.
pub fn way(v: &View, rows: Rows) -> El {
    let (car, locked) = v.menu.car(v.settings);
    let tune = v.settings.looks.of(car).tune();
    let on = tires(car, v.settings.looks.of(car));
    let how: String = match (fit(car).is_some(), tune.height, tune.camber) {
        _ if locked => return among("Tuning", "Once it is yours".into()),
        (false, ..) | (_, 0, 0) => "Stock".into(),
        (_, height, 0) => HEIGHTS[usize::from(height)].into(),
        (_, 0, camber) => format!("{} camber", CAMBERS[usize::from(camber)]),
        (_, height, camber) => format!("{}, {} camber", HEIGHTS[usize::from(height)], CAMBERS[usize::from(camber)].to_lowercase()),
    };
    // The tires come first, as they are what one feels.
    let how = match on {
        Tires::Street => how,
        _ if (tune.height, tune.camber) == (0, 0) => format!("{} tires", on.name()),
        _ => format!("{} tires, {}", on.name(), how.to_lowercase()),
    };
    let id = Id::OpenTuning;
    let ink = |normal| rows.ink(id, normal);
    rows.row(id, 54.0).kids([medium("Tuning", 27.0, ink(CREAM)), spring(), medium(how, 20.0, ink(DIM)), bold("›", 34.0, ink(ACCENT))])
}

pub fn page(v: &View, rows: Rows) -> Vec<El> {
    let s = v.settings;
    let (car, name) = (v.menu.car(s).0, v.menu.car(s).0.spec().name);
    let wear = s.looks.of(car);
    let tune = wear.tune();
    let (tunes, topic) = (fit(car).is_some(), v.menu.tunes(s).unwrap_or(Topic::Height));
    let (on, leans) = (tires(car, wear), topic == Topic::Camber);
    let note = |text: &str| medium(text, 20.0, DIM).inset();
    let steps = |id, label, all: &[&'static str], now: u8, can: bool| {
        if can { rows.choice(id, label, all[usize::from(now)]) } else { among(label, "Stock".into()) }
    };
    let why = match () {
        _ if !tunes => "A motorcycle can't sit any lower",
        _ if !lowers(car) => "It already sits as low as it goes",
        _ => "How high the car sits",
    };
    let mut list = panel(700.0).kids([
        // At a hole for golf carts everybody drives one, and most begin with a single car.
        if v.menu.dealt.is_some() || s.next_car(1).is_none() { among(sort(car), name.into()) } else { rows.choice(Id::Car, sort(car), name) },
        if tunes { rows.choice(Id::Tires, "Tires", on.name()) } else { among("Tires", "Stock".into()) },
        note(if tunes { "What it holds on to" } else { "It comes with its own" }),
        steps(Id::Height, "Height", &HEIGHTS, tune.height, lowers(car)),
        note(why),
        steps(Id::Camber, "Camber", &CAMBERS, tune.camber, tunes),
        note(if tunes { "How far the wheels lean in at the top" } else { "Its wheels lean when it does" }),
        spring(),
        if tunes && tune != Tune::default() { rows.button(Id::Stock, "Back to stock", 30.0) } else { rows.waiting("Back to stock", 30.0) },
        rows.button(Id::Back, "Back", 30.0),
    ]);
    // As high for every car, so that nothing moves.
    list.node.min_height = px(640);

    let (title, what) = match (leans, tune.height, tune.camber) {
        _ if !tunes => (name.to_string(), "There is nothing to tune on a motorcycle.".into()),
        (true, _, camber) => {
            let what = ["The wheels stand up straight.", "The tops of the wheels lean in a little.", "The tops of the wheels tuck in under the fenders."];
            (format!("Camber: {}", CAMBERS[usize::from(camber)]), what[usize::from(camber)].into())
        }
        (_, 0, _) => ("Height: Stock".into(), "The way it came from the factory.".into()),
        (_, height, _) => {
            let drop = Sits::of(car, wear).drop;
            let much = s.units.small(drop.abs());
            let what = match height {
                Tune::LIFTED => format!("{much} higher than stock, on bigger tires."),
                2 => format!("{much} lower than stock. As low as this car goes."),
                _ => format!("{much} lower than stock."),
            };
            (format!("Height: {}", HEIGHTS[usize::from(height)]), what)
        }
    };
    if topic == Topic::Tires {
        let (says, counts) = what_for(on);
        let boards = if counts { ("Rounds count for the leaderboards.", CREAM) } else { ("Rounds are not on the leaderboards.", ACCENT) };
        let show = panel(690.0).kids([
            frame().kids([bars(on)]),
            bold(format!("Tires: {}", on.name()), 32.0, CREAM).inset(),
            medium(says, 24.0, CREAM).wrap(620.0).inset(),
            medium(boards.0, 24.0, boards.1).inset(),
        ]);
        return both(list, show);
    }
    let show = panel(690.0).kids([
        picture(car, Mark::of(car, wear, leans), leans, if leans { format!("Leans in {:.0}°", Sits::of(car, wear).lean[0].to_degrees()) } else { "Stock height".into() }),
        bold(title, 32.0, CREAM).inset(),
        medium(what, 24.0, CREAM).wrap(620.0).inset(),
        medium(if tunes { "It drives the same, and friends see it." } else { "" }, 24.0, CREAM).inset(),
    ]);
    both(list, show)
}

fn both(list: El, show: El) -> Vec<El> {
    let mut both = line(22.0).kids([list, show]);
    both.node.align_items = AlignItems::Stretch;
    vec![heading("TUNING"), both]
}

/// One line about a kind of tires, and whether what is driven on it counts.
fn what_for(tires: Tires) -> (&'static str, bool) {
    match tires {
        Tires::Street => ("Good everywhere, best nowhere.", true),
        Tires::Slick => ("Holds like glue, until something is wet or loose.", false),
        Tires::Drift => ("Slides start early and are easy to hold.", false),
        Tires::OffRoad => ("For gravel, grass and rain. Less grip on a dry road.", false),
    }
}

/// How good it is on a dry road, a wet one, on gravel, and for sliding, 1 to 5. The numbers behind them are measured, see
/// `sim::Tires`.
fn marks(tires: Tires) -> [usize; 4] {
    [[4, 4, 3, 3], [5, 1, 1, 2], [3, 2, 2, 5], [2, 5, 5, 3]][tires as usize]
}

/// Those as bars, in front of the picture.
fn bars(tires: Tires) -> El {
    let node = Node {
        position_type: PositionType::Absolute,
        left: px(392),
        top: px(92),
        width: px(248),
        height: px(226),
        flex_direction: FlexDirection::Column,
        padding: UiRect::axes(px(14), px(12)),
        ..default()
    };
    let block = |on: bool| El::new(Node { width: px(39), height: px(12), ..default() }).fill(if on { ACCENT } else { EMPTY });
    El::new(node).fill(PANEL.with_alpha(0.975)).kids(["Dry road", "Wet road", "Gravel", "Sliding"].into_iter().zip(marks(tires)).map(|(name, mark)| {
        let mut name = medium(name, 20.0, CREAM);
        name.node.height = px(27);
        let mut row = column(0.0).kids([name, line(5.0).kids((0..5).map(|i| block(i < mark)))]);
        row.node.height = px(51);
        row
    }))
}

/// The size of the picture on this page.
const FRAME: (f32, f32) = (656.0, 656.0 * preview::SHOP_SIZE.1 / preview::SHOP_SIZE.0);

fn frame() -> El {
    let mut picture = El::new(Node { width: px(FRAME.0), height: px(FRAME.1), flex_shrink: 0.0, overflow: Overflow::clip(), ..default() });
    picture.goods = true;
    picture
}

/// The car as it stands, with a word on the lines that show what has changed.
fn picture(car: CarKind, mark: Option<Mark>, leans: bool, word: String) -> El {
    let (wide, high) = FRAME;
    frame().kids(mark.map(|mark| {
        const TALL: f32 = 30.0;
        let at = mark.at(car, leans) * Vec2::new(wide, high);
        // Behind the end of the line, or over it.
        let (left, top) = if leans { (px(at.x - 70.0), px(at.y - TALL - 4.0)) } else { (px(at.x + 8.0), px(at.y - TALL / 2.0)) };
        let node = Node { position_type: PositionType::Absolute, left, top, height: px(TALL), padding: UiRect::axes(px(8), px(0)), align_items: AlignItems::Center, ..default() };
        El::new(node).fill(PANEL.with_alpha(0.975)).kids([bold(word, 20.0, ACCENT)])
    }))
}
