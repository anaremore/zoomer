//! Tug of War on the screen: the ball and the goals (`stage`), the score (`board`), and a camera that gets out of the ball's
//! way (`crane`). The rules are in `sim::tug`.

mod board;
mod crane;
mod stage;

use bevy::prelude::*;
use sim::{Phase, TICK_RATE, tug::{ENOUGH, Ending, FALLS, NEXT, Tug, team}};

use crate::{Game, art::Rgb};
pub use crane::{Crane, middle, outside};
pub use stage::Overhead;

/// The team that pushes down the road, and the one that pushes up it.
const TEAMS: [Rgb; 2] = [0xF5B82E, 0x2FCDB0];
/// Seconds in which a goal is all that matters.
const CHEERS: f32 = 3.0;

pub fn plugin(app: &mut App) {
    app.add_plugins((board::plugin, stage::plugin));
}

/// The color of whoever has this place on the grid.
pub fn color(slot: usize) -> Color {
    let c = TEAMS[team(slot)];
    Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// Seconds until the next ball is down, if it isn't.
fn falls(tug: &Tug, tick: u32) -> Option<f32> {
    tug.game.is_up(tick).then(|| (tug.game.drops as f32 - tick as f32) / TICK_RATE as f32)
}

/// The two texts in the middle of the screen, as in `getaway::announce`.
pub fn announce(game: &Game, advice: Option<&str>) -> Option<[Option<String>; 2]> {
    let w = &game.world;
    let tug = w.tug.as_ref().filter(|_| !game.paused)?;
    let (me, rules) = (team(w.me.into()), &tug.game);
    let (ours, theirs) = (rules.goals[me], rules.goals[1 - me]);
    if let Some(over) = rules.over {
        let title = match over {
            Ending::Won(by) if usize::from(by) == me => "YOU WIN!",
            Ending::Won(_) => "THEY WIN",
            Ending::Draw => "ALL SQUARE",
        };
        let how = match over {
            Ending::Draw => "And the ball right in the middle.",
            _ if ours == theirs => "By a nose: the ball was in the other half.",
            _ => "",
        };
        return Some([Some(title.into()), Some(format!("{ours} : {theirs}\n{how}").trim_end().into())]);
    }
    if game.intro().is_some() {
        return Some([Some("PUSH IT THROUGH".into()), Some(format!("Your goal is behind you, theirs is behind the ball.\nFirst to {ENOUGH} wins."))]);
    }
    if w.phase != Phase::Playing {
        return Some([None, Some("Push!".into())]);
    }
    let [title, detail] = match falls(tug, w.tick) {
        Some(left) if left < FALLS => ["FORE!", ""],
        Some(left) if left > NEXT as f32 / TICK_RATE as f32 - CHEERS => match tug.lately {
            Some(by) if usize::from(by) == me => ["GOAL!", "Back to the middle"],
            Some(_) => ["THEY SCORED", "Back to the middle, with a full tank of boost"],
            None => ["", ""],
        },
        _ => ["", ""],
    };
    let title = if title.is_empty() { None } else { Some(title.into()) };
    Some([title, Some(advice.unwrap_or(detail).into())])
}
