//! `--clips <dir>` saves the clips of a hidden run there, asks for one after the first moment
//! worth it and `--clip-at <seconds>`, takes a break until it is made, and exits.
//! `--clip-worth <score>` waits for something better, and `--clip-break <n>` drives on in the
//! middle of it that many times.

use bevy::{
    app::AppExit,
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    prelude::*,
    window::PrimaryWindow,
};

use super::Clips;
use crate::{binds::Action, input::Controls, menu::Menu};

#[derive(Resource)]
struct Rehearsal {
    at: f64,
    worth: f32,
    breaks: u32,
    asked: bool,
    begun: bool,
    /// Seconds since something changed.
    since: f32,
}

pub fn folder() -> Option<std::path::PathBuf> {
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
        breaks: value("--clip-break").unwrap_or(0.0) as u32,
        asked: false,
        begun: false,
        since: 0.0,
    })
    .add_systems(Update, run.after(crate::input::read).before(super::take));
}

fn run(
    mut it: ResMut<Rehearsal>,
    mut clips: ResMut<Clips>,
    mut controls: ResMut<Controls>,
    menu: Res<Menu>,
    time: Res<Time<Real>>,
    window: Single<Entity, With<PrimaryWindow>>,
    mut keys: MessageWriter<KeyboardInput>,
    mut exit: MessageWriter<AppExit>,
) {
    it.since += time.delta_secs();
    let failed = it.begun && !clips.busy && clips.last.is_none();
    it.begun |= clips.busy;
    if failed || time.elapsed_secs() > 240.0 {
        eprintln!("No clip was made");
        exit.write(AppExit::error());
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
    if !it.asked {
        let seen = clips.moments.iter().any(|m| m.score >= it.worth && clips.clock > m.at + 0.8);
        if seen && clips.clock > it.at {
            controls.press(Action::Clip);
            (it.asked, it.since) = (true, 0.0);
        }
    } else if let Some(path) = clips.last.take() {
        println!("{}", path.display());
        exit.write(AppExit::Success);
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
