//! What is left of the job, in the corner where Getaway has its points.

use bevy::prelude::*;
use sim::meet;

use super::{DRIFTS, Jobs, Kind, ORDERS, Run, SPACES, is_there};
use crate::{
    Game,
    clips::Told,
    hud::{ACCENT, CREAM, DIM, EMPTY, PANEL},
    hurry::{self, clock},
    menu::{
        INK, Menu,
        ui::{El, Fonts, bold, column, line, medium, spring},
    },
    scene::Draw,
};

const WIDE: f32 = 330.0;
const GREEN: Color = Color::srgb(0.482, 0.878, 0.627);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, show.after(Draw).in_set(Told));
}

/// What to do, and what about it now.
fn words(run: &Run) -> (String, String) {
    let way = run.job.way;
    match run.job.kind {
        Kind::Drift => (format!("One drift, {:.0} seconds long", DRIFTS[way]), "Anywhere on the lot".into()),
        Kind::Pizza => {
            let low = match run.stop.checked_sub(1) {
                None => "Pull up at the pizza truck".into(),
                Some(i) => format!("Next: {}", ORDERS[way][i.min(2)].0),
            };
            ("Three pizzas, still hot".into(), low)
        }
        Kind::Park => {
            let backwards = SPACES[way].2;
            let low = if run.spoilt { "Touched! Drive out and try again" } else { "Don't touch either car" };
            (if backwards { "Back into the green space" } else { "Park in the green space" }.into(), low.into())
        }
        Kind::Lamps => ("Drive by all six lamps".into(), if run.lamps == 0 { "The clock starts at the first one" } else { "Any order you like" }.into()),
    }
}

fn card(run: &Run) -> El {
    let (title, low) = words(run);
    let mut top = line(10.0).kids([medium("Odd job", 18.0, DIM), spring()]);
    top = top.kids(run.left.map(|left| bold(clock(left), 27.0, hurry::ink(left))));
    top.node.min_height = px(32);
    let row = match run.job.kind {
        Kind::Drift => {
            // Only so many steps, as each is a new page.
            let share = (run.held / DRIFTS[run.job.way] * 60.0).floor() / 60.0;
            let full = El::new(Node { width: percent(share.min(1.0) * 100.0), height: percent(100), ..default() }).fill(GREEN);
            Some(El::new(Node { width: percent(100), height: px(12), ..default() }).fill(EMPTY).kids([full]))
        }
        Kind::Pizza => Some(line(8.0).kids((1..=3).map(|i| {
            // Boxes: full in the car, and empty places for those that are gone.
            let color = if run.stop > 0 && run.stop <= i { ACCENT } else if run.stop > i { GREEN } else { EMPTY };
            El::new(Node { width: px(40), height: px(12), border_radius: BorderRadius::all(px(2)), ..default() }).fill(color)
        }))),
        Kind::Lamps => Some(line(8.0).kids(["A", "B", "C", "D", "E", "F"].into_iter().take(meet::LAMPS.len()).enumerate().map(|(i, name)| {
            let seen = run.lamps & 1 << i != 0;
            let (paper, ink) = if seen { (GREEN, INK) } else { (EMPTY, CREAM) };
            let mut chip = El::new(Node { width: px(32), height: px(28), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }).fill(paper);
            chip.node.border_radius = BorderRadius::all(px(4));
            chip.kids([bold(name, 18.0, ink)])
        }))),
        Kind::Park => None,
    };
    let mut paper = column(5.0).fill(PANEL).edge(ACCENT).kids([top, bold(title, 23.0, CREAM).wrap(WIDE - 38.0)]).kids(row).kids([medium(low, 17.0, DIM).wrap(WIDE - 38.0)]);
    (paper.node.padding, paper.node.border, paper.node.width) = (UiRect::new(px(16), px(16), px(6), px(12)), UiRect::left(px(6)), px(WIDE));
    (paper.node.position_type, paper.node.right, paper.node.top) = (PositionType::Absolute, px(28), px(24));
    El::new(Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }).kids([paper])
}

fn show(mut commands: Commands, (game, jobs, menu, fonts): (Res<Game>, Res<Jobs>, Res<Menu>, Res<Fonts>), mut shown: Local<Option<(El, Entity)>>) {
    let page = jobs.run.as_ref().filter(|_| is_there(&game) && !menu.open).map(card);
    if shown.as_ref().map(|s| &s.0) == page.as_ref() {
        return;
    }
    if let Some((_, old)) = shown.take() {
        commands.entity(old).despawn();
    }
    if let Some(page) = page {
        let root = page.spawn(&mut commands, &fonts, None, 0.0);
        *shown = Some((page, root));
    }
}
