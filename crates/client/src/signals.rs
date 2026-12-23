//! Horn and siren. Nothing here changes how the game plays yet; pursuit modes will.

use bevy::prelude::*;
use sim::CarKind;

use crate::{
    Game,
    binds::Action,
    input::{self, Controls},
    menu::Menu,
    scene,
};

// Button numbers for a G29: cross and triangle.

/// What the player's car is sounding. Audio plays it and the scene flashes the lights.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Signals {
    /// On while held.
    pub horn: bool,
    /// Switched on and off. Only police cars have one.
    pub siren: bool,
    /// What the player last chose, kept while a menu silences the siren.
    siren_on: bool,
    siren_held: bool,
    /// Held since a menu was up, so it picked something there and must not honk.
    horn_spent: bool,
    was_quiet: bool,
    /// We were in a chase that had begun.
    chased: bool,
}

/// What the player is holding down, and what they are driving.
#[derive(Clone, Copy, Default)]
struct Held {
    horn: bool,
    siren: bool,
    /// A menu is up, the game is paused or the window is in the background.
    quiet: bool,
    police: bool,
    bot: bool,
    /// Getaway is on, and the police are allowed to go.
    chase: bool,
}

impl Signals {
    fn next(self, held: Held) -> Self {
        // A menu closes on the same press that chose something in it, so the frame
        // after a menu still counts as one.
        let quiet = held.quiet || self.was_quiet;
        let horn_spent = held.horn && (quiet || self.horn_spent);
        let pressed = held.siren && !self.siren_held && !quiet;
        // The computer always drives with its siren on.
        // Nobody has to look for the button when a chase begins.
        let begins = held.chase && !self.chased;
        let siren_on = held.police && ((self.siren_on ^ pressed) || held.bot || begins);
        Self {
            horn: held.horn && !horn_spent,
            siren: siren_on && !held.quiet,
            siren_on,
            siren_held: held.siren,
            horn_spent,
            was_quiet: held.quiet,
            chased: held.chase,
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Signals>()
        .add_systems(Update, read.after(input::read).before(scene::Draw).before(crate::clips::begin));
}

pub fn read(
    controls: Res<Controls>,
    game: Res<Game>,
    menu: Res<Menu>,
    mut signals: ResMut<Signals>,
) {
    let next = signals.next(Held {
        horn: game.world.foot.is_none() && controls.holds(Action::Horn),
        siren: controls.holds(Action::Siren),
        // The bot drives on in a background window.
        quiet: if game.bot { menu.open } else { game.hands_off },
        police: game.world.foot.is_none() && game.world.car.kind == CarKind::Police,
        bot: game.bot,
        chase: game.world.chase.is_some() && !game.onlooker && game.world.tick >= sim::GO_TICK,
    });
    signals.set_if_neq(next);
}
