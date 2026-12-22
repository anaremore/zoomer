//! `--reel <dir> --items "blast_kraken buddy_rex+bobble_goat" --scene end --moments "0.5 1 2"`:
//! a series of pictures of things from the shop, to see how they move. Then the game closes.
//!
//! Scenes: `shop`, `end` (golf), `line` (race), and `drive`, `hood` and `cockpit` among traffic.
//! `--time` says how long frames take from the first of the pictures on.
//! With `--car`, `--road`, `--rain`, `--driver` and `--size` as always.

use std::collections::VecDeque;

use bevy::{app::AppExit, prelude::*, render::view::screenshot::save_to_disk};
use sim::Mode;

use super::{Id, Menu};
use crate::{
    Game, MatchSetup,
    settings::{Screen, Settings, View},
    shop,
};

#[derive(Resource)]
struct Reel {
    folder: String,
    items: VecDeque<String>,
    scene: String,
    moments: Vec<f32>,
    setup: MatchSetup,
    /// How many pictures of this item there are, and since when it is on.
    taken: usize,
    clock: Option<f32>,
    rest: f32,
}

pub fn add(app: &mut App, folder: String, setup: MatchSetup) {
    let args: Vec<String> = std::env::args().collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned()).unwrap_or_default();
    if let Err(e) = std::fs::create_dir_all(&folder) {
        eprintln!("Could not create {folder}: {e}");
    }
    app.insert_resource(Reel {
        folder,
        items: value("--items").split_whitespace().map(String::from).collect(),
        scene: value("--scene"),
        moments: value("--moments").split_whitespace().filter_map(|m| m.parse().ok()).collect(),
        setup,
        taken: 0,
        clock: None,
        // For the shaders to be ready.
        rest: 3.0,
    })
    .add_systems(First, run);
}

fn run(world: &mut World) {
    let dt = world.resource::<Time<Real>>().delta_secs();
    world.resource_scope(|world, mut reel: Mut<Reel>| {
        let reel = &mut *reel;
        reel.rest -= dt;
        if reel.rest > 0.0 {
            return;
        }
        let Some(item) = reel.items.front() else {
            if std::env::args().any(|a| a == "--time") {
                crate::timing::report();
            }
            world.write_message(AppExit::Success);
            return;
        };
        let Some(clock) = &mut reel.clock else {
            put_on(world, item, &reel.scene, reel.setup);
            reel.clock = Some(0.0);
            // A screen takes a frame to change.
            reel.rest = 0.05;
            return;
        };
        // The end of a round is timed from where it starts.
        let waits = matches!(&*reel.scene, "end" | "line") && world.resource::<Game>().finale.is_none();
        if !waits {
            *clock += dt;
        }
        match reel.moments.get(reel.taken) {
            Some(next) if *clock >= *next => {
                reel.taken += 1;
                if reel.taken == 1 {
                    crate::timing::restart();
                }
                let path = format!("{}/{}-{}-{:02}.png", reel.folder, item, reel.scene, reel.taken);
                let shot = world.resource::<crate::offscreen::Canvas>().shot();
                world.spawn(shot).observe(save_to_disk(path));
            }
            None => {
                reel.items.pop_front();
                (reel.taken, reel.clock, reel.rest) = (0, None, 0.4);
            }
            _ => {}
        }
    });
}

fn put_on(world: &mut World, items: &str, scene: &str, setup: MatchSetup) {
    let mut settings = world.resource_mut::<Settings>();
    let mut outfit = settings.outfit();
    outfit.wear = default();
    let found: Vec<_> = items.split('+').filter_map(shop::find).collect();
    if scene != "shop" {
        found.iter().for_each(|i| outfit.put_on(i));
    }
    settings.set_outfit(outfit);
    settings.style_points = 48_250;
    (settings.aces, settings.rival) = (3, Some(crate::people::cast::look(4)));
    settings.view = match scene {
        "cockpit" => View::Cockpit,
        "hood" => View::Hood,
        _ => settings.view,
    };
    let car = settings.car;
    // Nobody has to click on the window for it to go on.
    world.resource_mut::<Menu>().automated = true;
    let mut screen = Screen::Playing;
    if scene == "shop" {
        screen = Screen::Shop;
        let at = found.first().and_then(|f| shop::ITEMS.iter().position(|i| i.key == f.key));
        let mut menu = world.resource_mut::<Menu>();
        menu.focus = at.map(Id::Goods);
        menu.looked = at;
        menu.shelf = found.first().map_or(menu.shelf, |i| i.shelf());
    }
    world.resource_mut::<NextState<Screen>>().set(screen);
    let mut game = world.resource_mut::<Game>();
    match scene {
        "shop" => {}
        "end" => game.begin_encore(setup, car),
        "line" => {
            game.begin(MatchSetup { mode: Mode::Race, density: crate::NO_TRAFFIC, ..setup }, car, false);
            game.world.phase = sim::Phase::Playing;
            (game.world.car.s, game.world.car.speed) = (sim::COURSE_LENGTH - 60.0, 62.0);
        }
        _ => {
            game.begin(setup, car, true);
            game.backdrop = false;
            game.world.skip_intro();
        }
    }
}
