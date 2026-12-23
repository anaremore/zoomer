//! `--emotes <dir>`: a hidden run that goes through emotes one after the other and takes a
//! picture of each, or as many as `--moments` has ("0.6 1.4"), then closes.
//!
//! `--only "wave dance:robot"` names some instead of all gestures, `--on-foot` gets out first,
//! `--behind` leaves the camera behind them, `--cup` is beside the first cup of Putt Palace, and `--open` takes the wheel instead. With
//! `--road`, `--car`, `--driver`, `--view` and `--size` as always.

use bevy::{app::AppExit, prelude::*, render::view::screenshot::save_to_disk};
use sim::Walker;

use super::{Choice, Emotes, PLACES, Picker, Shown, USUAL};
use crate::{Game, epic::Groove, menu::Menu, offscreen::Canvas, people::gestures::Gesture, scene::Draw, settings::Settings};

#[derive(Resource)]
struct Rehearsal {
    folder: String,
    list: Vec<Choice>,
    moments: Vec<f32>,
    foot: bool,
    behind: bool,
    cup: bool,
    open: bool,
    /// Which one is on, and how many pictures there are of it.
    now: usize,
    taken: usize,
    since: f32,
}

pub fn plugin(app: &mut App) {
    let args: Vec<String> = std::env::args().collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned());
    let has = |name: &str| args.iter().any(|a| a == name);
    let Some(folder) = value("--emotes") else { return };
    if let Err(e) = std::fs::create_dir_all(&folder) {
        eprintln!("Could not create {folder}: {e}");
    }
    let list = value("--only").map(|l| l.split_whitespace().filter_map(Choice::from_text).collect());
    let moments = value("--moments").map(|m| m.split_whitespace().filter_map(|m| m.parse().ok()).collect());
    app.insert_resource(Rehearsal {
        folder,
        list: list.unwrap_or_else(|| Gesture::ALL.map(Choice::Gesture).to_vec()),
        moments: moments.unwrap_or_else(|| vec![1.1]),
        foot: has("--on-foot"),
        behind: has("--behind"),
        cup: has("--cup"),
        open: has("--open"),
        now: 0,
        taken: 0,
        // For the shaders to be ready.
        since: -6.0,
    })
    .add_systems(Update, run.after(super::run).before(Draw));
}

fn run(
    mut commands: Commands,
    mut it: ResMut<Rehearsal>,
    (time, groove, canvas): (Res<Time<Real>>, Res<Groove>, Res<Canvas>),
    (mut game, mut menu): (ResMut<Game>, ResMut<Menu>),
    mut settings: ResMut<Settings>,
    mut emotes: ResMut<Emotes>,
    mut picker: ResMut<Picker>,
    mut controls: ResMut<crate::input::Controls>,
    mut exit: MessageWriter<AppExit>,
) {
    let it = &mut *it;
    // Nobody has to click on the window for it to go on.
    menu.automated = true;
    it.since += time.delta_secs().min(0.05);
    let Some(&choice) = it.list.get(it.now) else {
        if it.since > 1.5 {
            exit.write(AppExit::Success);
        }
        return;
    };
    if it.foot && game.world.foot.is_none() && it.since > -3.0 {
        let car = &game.world.car;
        // Beside the tail, where there is room.
        let (mut x, mut s, mut y) = (car.x + 1.9, car.s - 4.5, 0.0);
        if it.cup {
            let hole = &sim::putt::holes()[0];
            (x, s) = (hole.cup.0 - 1.0, hole.cup.1 - 0.3);
            y = hole.floor(x, s);
            (game.world.car.x, game.world.car.s) = (hole.cup.0 + 2.2, hole.cup.1 - 5.0);
        }
        game.bot = false;
        game.world.car.speed = 0.0;
        game.world.foot = Some(Walker { y, ..Walker::at(x, s, 0.0) });
    }
    if it.foot {
        // From the front, unless it is about what the player sees.
        controls.orbit = Vec2::new(if it.behind { 0.0 } else { 2.75 }, -0.12);
    }
    if it.since < 0.0 {
        return;
    }
    if it.taken == 0 && emotes.me.is_none() {
        // It has everything on its wheel, whoever plays.
        let part = match choice {
            Choice::Dance(d) => protocol::Emote::Dance(d),
            _ => choice.emote(&settings),
        };
        // Nothing of this is saved.
        settings.bought = crate::shop::ITEMS.iter().map(|i| i.key.into()).collect();
        settings.emotes = if it.list.len() < PLACES { USUAL } else { std::array::from_fn(|i| it.list[i]) };
        let shown = Shown::new(part, &groove, game.world.foot.is_some());
        emotes.me = Some(shown);
        it.since = 0.0;
    }
    if it.open {
        (picker.open, picker.choice) = (true, settings.emotes.iter().position(|c| *c == choice));
    }
    if it.moments.get(it.taken).is_some_and(|at| it.since >= *at) {
        let name = choice.to_text().replace(':', "-");
        commands.spawn(canvas.shot()).observe(save_to_disk(format!("{}/{name}-{}.png", it.folder, it.taken)));
        it.taken += 1;
    } else if it.taken >= it.moments.len() && it.since > it.moments.last().copied().unwrap_or(0.0) + 0.2 {
        emotes.me = None;
        (it.now, it.taken, it.since) = (it.now + 1, 0, -0.4);
    }
}
