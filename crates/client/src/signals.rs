//! Horn and siren. Nothing here changes how the game plays yet; pursuit modes will.

use bevy::prelude::*;
use sim::CarKind;

use crate::{
    Game,
    input::{self, Controls},
    menu::Menu,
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
    /// What the player last chose, kept while a menu silences the siren.
    siren_on: bool,
    siren_held: bool,
    /// Held since a menu was up, so it picked something there and must not honk.
    horn_spent: bool,
    was_quiet: bool,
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
}

impl Signals {
    fn next(self, held: Held) -> Self {
        // A menu closes on the same press that chose something in it, so the frame
        // after a menu still counts as one.
        let quiet = held.quiet || self.was_quiet;
        let horn_spent = held.horn && (quiet || self.horn_spent);
        let pressed = held.siren && !self.siren_held && !quiet;
        // The computer always drives with its siren on.
        let siren_on = held.police && ((self.siren_on ^ pressed) || held.bot);
        Self {
            horn: held.horn && !horn_spent,
            siren: siren_on && !held.quiet,
            siren_on,
            siren_held: held.siren,
            horn_spent,
            was_quiet: held.quiet,
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Signals>()
        .add_systems(Update, read.after(input::read).before(scene::Draw));
}

fn read(
    keys: Res<ButtonInput<KeyCode>>,
    controls: Res<Controls>,
    game: Res<Game>,
    menu: Res<Menu>,
    mut signals: ResMut<Signals>,
) {
    let button = |b: usize| controls.wheel.buttons.contains(&b);
    let next = signals.next(Held {
        horn: game.world.foot.is_none()
            && (keys.pressed(KeyCode::KeyF) || button(HORN_BUTTON) || button(input::pad::LEFT_STICK)),
        siren: keys.pressed(KeyCode::KeyG) || button(SIREN_BUTTON) || button(input::pad::UP),
        // The bot drives on in a background window.
        quiet: if game.bot { menu.open } else { game.hands_off },
        police: game.world.foot.is_none() && game.world.car.kind == CarKind::Police,
        bot: game.bot,
    });
    signals.set_if_neq(next);
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRIVING: Held = Held { horn: false, siren: false, quiet: false, police: true, bot: false };

    #[test]
    fn a_button_that_picked_something_in_a_menu_does_not_honk() {
        let press = Held { horn: true, siren: true, ..DRIVING };
        let s = Signals::default().next(Held { quiet: true, ..DRIVING });
        // The press itself closes the menu, then stays down for a while.
        let s = s.next(press);
        assert!(!s.horn && !s.siren);
        let s = s.next(press);
        assert!(!s.horn && !s.siren);
        // Letting go and pressing again works as usual.
        let s = s.next(DRIVING).next(press);
        assert!(s.horn && s.siren);
    }

    #[test]
    fn menus_silence_both_and_the_siren_comes_back() {
        let s = Signals::default().next(Held { siren: true, ..DRIVING }).next(DRIVING);
        assert!(s.siren);
        let paused = s.next(Held { horn: true, quiet: true, ..DRIVING });
        assert!(!paused.horn && !paused.siren);
        assert!(paused.next(DRIVING).siren);
    }

    #[test]
    fn only_police_cars_have_a_siren() {
        let s = Signals::default().next(Held { siren: true, police: false, ..DRIVING });
        assert!(!s.siren);
        assert!(Signals::default().next(Held { bot: true, ..DRIVING }).siren);
    }
}
