//! Sound. Listens for [`GameEvent`] and reads `Game` and `Settings`.

use bevy::prelude::*;

/// Every rule event, forwarded once per occurrence.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct GameEvent(#[allow(dead_code)] pub sim::Event);

pub fn plugin(app: &mut App) {
    app.add_message::<GameEvent>();
}
