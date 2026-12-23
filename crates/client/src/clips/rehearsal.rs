//! `--clips <dir>` saves the clips of a hidden run there, asks for one after the first moment
//! worth it and `--clip-at <seconds>`, takes a break until it is made, and exits.
//! `--clip-worth <score>` waits for something better, and `--clip-break <n>` drives on in the
//! middle of it that many times. With `--clip-card` it is the button on the card
//! at the end of the round instead of the key. With `--clip-screens` there are also pictures of what the player sees
//! before, in the middle of it and at the end.

use std::path::PathBuf;

use bevy::{
    app::AppExit,
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    prelude::*,
    render::view::screenshot::save_to_disk,
    window::PrimaryWindow,
};

use super::Clips;
use crate::{Game, binds::Action, input::Controls, menu::Menu, offscreen::Canvas};

#[derive(Resource)]
struct Rehearsal {
    at: f64,
    worth: f32,
    breaks: u32,
    card: bool,
    asked: bool,
    begun: bool,
    screens: Option<PathBuf>,
    taken: usize,
    /// Seconds since it was saved.
    over: Option<f32>,
    /// The world in the pause, as nothing in it may change while a clip is drawn.
    before: Option<String>,
    /// Seconds since something changed.
    since: f32,
}

pub fn folder() -> Option<PathBuf> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == "--clips").and_then(|i| args.get(i + 1)).map(Into::into)
}

pub fn plugin(app: &mut App) {
    if folder().is_none() {
        return;
    }
    let args: Vec<String> = std::env::args().collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)?.parse::<f32>().ok());
    app.insert_resource(Rehearsal {
        at: value("--clip-at").unwrap_or(6.0).into(),
        worth: value("--clip-worth").unwrap_or(20.0),
        card: args.iter().any(|a| a == "--clip-card"),
        breaks: value("--clip-break").unwrap_or(0.0) as u32,
        asked: false,
        begun: false,
        screens: folder().filter(|_| args.iter().any(|a| a == "--clip-screens")),
        taken: 0,
        over: None,
        before: None,
        since: 0.0,
    })
    .add_systems(Update, run.after(crate::input::read).before(super::take));
}

fn run(
    (mut commands, canvas): (Commands, Res<Canvas>),
    mut it: ResMut<Rehearsal>,
    clips: Res<Clips>,
    mut controls: ResMut<Controls>,
    (mut menu, game): (ResMut<Menu>, Res<Game>),
    time: Res<Time<Real>>,
    window: Single<Entity, With<PrimaryWindow>>,
    mut keys: MessageWriter<KeyboardInput>,
    mut exit: MessageWriter<AppExit>,
) {
    it.since += time.delta_secs();
    let failed = it.begun && !clips.busy && clips.last.is_none();
    it.begun |= clips.busy;
    if failed || time.elapsed_secs() > 150.0 {
        let (asked, waits, open) = (it.asked, clips.waiting.len(), menu.open);
        eprintln!("No clip was made: asked {asked}, {waits} waiting, busy {}, menu {open}, clock {:.1}", clips.busy, clips.clock);
        exit.write(AppExit::error());
    }
    if !game.paused {
        it.before = None;
    } else if it.asked && it.before.is_none() {
        it.before = Some(format!("{:?}", game.world));
    } else if it.over == Some(0.0) && it.before.as_ref().is_some_and(|w| *w != format!("{:?}", game.world)) {
        eprintln!("The world is not what it was before the clip");
        exit.write(AppExit::error());
        return;
    }
    let done = [it.asked, clips.busy && it.since > 1.5, it.over.is_some_and(|t| t > 0.4)];
    if let Some(folder) = &it.screens && done.get(it.taken) == Some(&true) {
        commands.spawn(canvas.shot()).observe(save_to_disk(folder.join(format!("screen {}.png", it.taken))));
        it.taken += 1;
    }
    let mut escape = || {
        keys.write(KeyboardInput {
            key_code: KeyCode::Escape,
            logical_key: Key::Escape,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: *window,
        });
    };
    if it.card {
        if !it.asked && crate::results::is_ready(&game) {
            menu.saves_clip = true;
            (it.asked, it.since) = (true, 0.0);
        }
        // Everything stands still there anyway.
        if clips.last.is_none() {
            return;
        }
    }
    if !it.asked {
        let seen = clips.moments.iter().any(|m| m.score >= it.worth && clips.clock > m.at + 0.8);
        if seen && clips.clock > it.at {
            controls.press(Action::Clip);
            (it.asked, it.since) = (true, 0.0);
        }
    } else if let Some(path) = &clips.last {
        // The last picture has to be written too.
        let over = it.over.map_or(0.0, |t| t + time.delta_secs());
        it.over = Some(over);
        if over > 1.5 {
            println!("{}", path.display());
            exit.write(AppExit::Success);
        }
    } else if !clips.waiting.is_empty() && !menu.open && it.since > 3.0 {
        escape();
        it.since = 0.0;
    } else if it.breaks > 0 && clips.busy && menu.open && it.since > 2.0 {
        // Back to the road, and into the pause again.
        escape();
        it.breaks -= 1;
        it.since = 0.0;
    } else if clips.busy && !menu.open && it.since > 1.5 {
        escape();
        it.since = 0.0;
    }
}
