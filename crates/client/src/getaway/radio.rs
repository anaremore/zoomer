//! What comes over the police radio, which the robber listens to as well.

use bevy::prelude::*;
use sim::chase::{Chase, Ending};

use super::Round;
use crate::{
    Game,
    clips::Told,
    menu::Menu,
    net::Session,
    people::barks::{Barks, Moment, Who},
    scene::Draw,
    settings::Settings,
};

pub fn plugin(app: &mut App) {
    app.add_systems(Update, listen.after(Draw).in_set(Told));
}

fn listen(
    (game, session, menu, settings): (Res<Game>, Res<Session>, Res<Menu>, Res<Settings>),
    mut barks: ResMut<Barks>,
    mut before: Local<Option<(Chase, u32)>>,
) {
    let Some(round) = Round::of(&game, &session).filter(|_| !menu.open && settings.commentator) else {
        *before = None;
        return;
    };
    let (now, tick) = (*round.chase, game.world.tick);
    let Some((was, then)) = before.replace((now, tick)) else { return };
    // Another round.
    if tick < then {
        return;
    }
    let go = |tick: u32| tick > sim::GO_TICK + sim::TICK_RATE / 2;
    let hot = |c: &Chase| c.bar > 0.5;
    let moment = match () {
        _ if now.ending != was.ending => match now.ending {
            Some(Ending::Busted) => Moment::Busted,
            Some(Ending::Away) => Moment::Away,
            Some(Ending::Outlasted) => Moment::Outlasted,
            _ => return,
        },
        _ if go(tick) && !go(then) => Moment::Heist,
        _ if now.van.is_some() && was.van.is_none() => Moment::Van,
        _ if now.spikes.is_some_and(|s| s.used) && was.spikes.is_some_and(|s| !s.used) => Moment::Flat,
        _ if now.spikes.is_some() && was.spikes.is_none() => Moment::Spikes,
        _ if now.unknown != was.unknown => Moment::Swap,
        _ if now.bags < was.bags => Moment::Bag,
        _ if was.in_sight && !now.in_sight => Moment::Lost,
        _ if hot(&now) && !hot(&was) => Moment::Close,
        _ => return,
    };
    let last = matches!(moment, Moment::Busted | Moment::Away | Moment::Outlasted);
    // These can't wait for somebody to finish their sentence.
    if last || matches!(moment, Moment::Heist | Moment::Van | Moment::Spikes | Moment::Swap) {
        barks.say(Who::Dispatch, moment);
    } else {
        barks.butt_in(Who::Dispatch, moment);
    }
}
