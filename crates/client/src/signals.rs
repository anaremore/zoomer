//! Horn and siren. Nothing here changes how the game plays yet; pursuit modes will.

use bevy::prelude::*;
use sim::CarKind;

use crate::{
    Game,
    input::{self, Controls},
    scene,
};

// Button numbers for a G29: cross and triangle.
const HORN_BUTTON: usize = 0;
const SIREN_BUTTON: usize = 3;

/// What the player's car is sounding. Audio plays it and the scene flashes the lights.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Signals {
    /// On while held.
    pub horn: bool,
    /// Switched on and off. Only police cars have one.
    pub siren: bool,
    siren_held: bool,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Signals>()
        .add_systems(Update, read.after(input::read).before(scene::Draw));
}

fn read(
    keys: Res<ButtonInput<KeyCode>>,
    controls: Res<Controls>,
    game: Res<Game>,
    mut signals: ResMut<Signals>,
) {
    let button = |b: usize| controls.wheel.buttons.contains(&b);
    let siren = keys.pressed(KeyCode::KeyG) || button(SIREN_BUTTON);
    let mut next = *signals;
    next.horn = !game.paused && (keys.pressed(KeyCode::KeyF) || button(HORN_BUTTON));
    next.siren ^= siren && !signals.siren_held && !game.paused;
    // The computer always drives with its siren on.
    next.siren |= game.bot;
    next.siren &= game.world.car.kind == CarKind::Police;
    next.siren_held = siren;
    signals.set_if_neq(next);
}
