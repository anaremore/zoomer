//! The page about how a car stands: how high, and how far its wheels lean in. It is free, only for looks, and each car
//! remembers its own. What a car has room for is in `crate::tuning`.

use bevy::prelude::*;
use sim::CarKind;

use super::{
    Ctx, Id, Layer, Menu,
    pages::{View, among, heading, sort},
    ui::{El, Rows, bold, line, medium, panel, spring},
};
use crate::{
    audio::UiSound,
    hud::{ACCENT, CREAM, DIM, PANEL},
    preview::{self, Mark},
    settings::Settings,
    tuning::{Sits, Tune, fit},
};

const HEIGHTS: [&str; 3] = ["Stock", "Low", "Slammed"];
const CAMBERS: [&str; 3] = ["Stock", "Some", "Lots"];

impl Menu {
    /// Whether the page about tuning is open, and whether its picture is about how the wheels lean.
    pub fn tunes(&self, settings: &Settings) -> Option<bool> {
        let open = self.layers.last().is_some_and(|(layer, _)| *layer == Layer::Tuning) && self.board.is_none();
        // The only thing there is on some cars.
        open.then(|| self.leans || !lowers(self.car(settings).0) && fit(self.car(settings).0).is_some())
    }
}

/// Whether it can sit lower than it came from the factory.
fn lowers(car: CarKind) -> bool {
    fit(car).is_some_and(|f| f.slam > 0.0)
}

impl Ctx<'_> {
    fn tuned(&mut self, tune: Tune) {
        let car = self.menu.car(&self.settings).0;
        let wear = self.settings.looks.of(car).tuned(tune);
        self.settings.looks.put(car, wear);
    }

    /// The next height, or the next way for the wheels to lean.
    pub(super) fn tune(&mut self, id: Id, by: i32) {
        let mut tune = self.settings.looks.of(self.menu.car(&self.settings).0).tune();
        let it = if id == Id::Height { &mut tune.height } else { &mut tune.camber };
        *it = (i32::from(*it) + by).rem_euclid(HEIGHTS.len() as i32) as u8;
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
    let how = match (fit(car).is_some(), tune.height, tune.camber) {
        _ if locked => return among("Tuning", "Once it is yours".into()),
        (false, ..) | (_, 0, 0) => "Stock".into(),
        (_, height, 0) => HEIGHTS[usize::from(height)].into(),
        (_, 0, camber) => format!("{} camber", CAMBERS[usize::from(camber)]),
        (_, height, camber) => format!("{}, {} camber", HEIGHTS[usize::from(height)], CAMBERS[usize::from(camber)].to_lowercase()),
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
    let (tunes, leans) = (fit(car).is_some(), v.menu.tunes(s).unwrap_or_default());
    let note = |text: &str| medium(text, 20.0, DIM).inset();
    let steps = |id, label, all: [&str; 3], now: u8, can: bool| {
        if can { rows.choice(id, label, all[usize::from(now)]) } else { among(label, "Stock".into()) }
    };
    let why = match () {
        _ if !tunes => "A motorcycle can't sit any lower",
        _ if !lowers(car) => "It already sits as low as it goes",
        _ => "How high the car sits",
    };
    let mut list = panel(700.0).kids([
        // At a hole for golf carts everybody drives one, and most begin with a single car.
        if v.menu.cart || s.next_car(1).is_none() { among(sort(car), name.into()) } else { rows.choice(Id::Car, sort(car), name) },
        steps(Id::Height, "Height", HEIGHTS, tune.height, lowers(car)),
        note(why),
        steps(Id::Camber, "Camber", CAMBERS, tune.camber, tunes),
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
            let much = s.units.small(Sits::of(car, wear).drop);
            let most = if height == 2 { " As low as this car goes." } else { "" };
            (format!("Height: {}", HEIGHTS[usize::from(height)]), format!("{much} lower than stock.{most}"))
        }
    };
    let show = panel(690.0).kids([
        picture(car, Mark::of(car, wear, leans), leans, if leans { format!("Leans in {:.0}°", Sits::of(car, wear).lean[0].to_degrees()) } else { "Stock height".into() }),
        bold(title, 32.0, CREAM).inset(),
        medium(what, 24.0, CREAM).wrap(620.0).inset(),
        medium(if tunes { "It drives the same, and friends see it." } else { "" }, 24.0, CREAM).inset(),
    ]);
    let mut both = line(22.0).kids([list, show]);
    both.node.align_items = AlignItems::Stretch;
    vec![heading("TUNING"), both]
}

/// The car as it stands, with a word on the lines that show what has changed.
fn picture(car: CarKind, mark: Option<Mark>, leans: bool, word: String) -> El {
    let wide = 656.0;
    let high = wide * preview::SHOP_SIZE.1 / preview::SHOP_SIZE.0;
    let mut picture = El::new(Node { width: px(wide), height: px(high), flex_shrink: 0.0, overflow: Overflow::clip(), ..default() });
    picture.goods = true;
    picture.kids(mark.map(|mark| {
        const TALL: f32 = 30.0;
        let at = mark.at(car, leans) * Vec2::new(wide, high);
        // Behind the end of the line, or over it.
        let (left, top) = if leans { (px(at.x - 70.0), px(at.y - TALL - 4.0)) } else { (px(at.x + 8.0), px(at.y - TALL / 2.0)) };
        let node = Node { position_type: PositionType::Absolute, left, top, height: px(TALL), padding: UiRect::axes(px(8), px(0)), align_items: AlignItems::Center, ..default() };
        El::new(node).fill(PANEL.with_alpha(0.975)).kids([bold(word, 20.0, ACCENT)])
    }))
}
