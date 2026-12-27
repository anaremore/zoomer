//! Cut Up with friends: who is ahead, going again beside one of them, and watching them.
//!
//! Friends may be kilometers away, where there is neither road nor traffic of ours. So whoever
//! watches goes along with them, unseen: see `sim::World::look_on`.

use bevy::prelude::*;
use sim::HALF_ROAD;

use super::ROAD;
use crate::{
    Game,
    binds::{Action, Labels, Names},
    clips::Told,
    finale::thousands,
    hud::{ACCENT, CREAM, DIM, PANEL},
    hurry,
    input::Controls,
    menu::{
        Menu,
        pages::player_color,
        ui::{El, Fonts, bold, column, dot, line, medium, spring},
    },
    net::{Room, Runner, Session, Status},
    scene::Draw,
    settings::{Settings, Units},
    track::at,
};

/// Seconds between two looks at the points of the others.
const LOOK: f32 = 0.5;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, board.after(Draw).in_set(Told));
}

fn in_match<'a>(game: &Game, session: &'a Session) -> Option<&'a Room> {
    session.room.as_ref().filter(|_| session.status == Status::Playing && game.world.is_cut_up() && game.world.is_guided())
}

/// Seconds that are left of a match that is on.
pub fn time_left(game: &Game, session: &Session) -> Option<f32> {
    in_match(game, session).and(session.time_left).filter(|_| game.world.tick >= sim::GO_TICK)
}

/// Whether a run that is over can be followed by another one in this match.
pub fn may_go_again(game: &Game, session: &Session) -> bool {
    in_match(game, session).is_some() && game.wreck.is_some() && session.time_left.is_none_or(|left| left > 0.0)
}

/// Where the nearest friend is who is still going.
pub fn nearest(game: &Game, session: &Session) -> Option<f32> {
    let here = game.world.car.s;
    session.runners.iter().filter(|r| r.going).map(|r| r.s).min_by(|a, b| (a - here).abs().total_cmp(&(b - here).abs()))
}

fn going(session: &Session) -> Vec<u8> {
    session.runners.iter().filter(|r| r.going).map(|r| r.id).collect()
}

/// Looks at the next one of those who are still going, if there is anybody.
pub fn next(game: &mut Game, session: &Session) {
    let going = going(session);
    if !going.is_empty() {
        let after = game.spectates.and_then(|id| going.iter().position(|g| *g == id)).map_or(0, |i| i + 1);
        game.spectates = Some(going[after % going.len()]);
    }
}

/// Whoever is out can watch the others: `Action::Camera` goes from one to the next.
pub fn watch(controls: Res<Controls>, mut session: ResMut<Session>, mut game: ResMut<Game>) {
    if !game.world.is_cut_up() {
        return;
    }
    // Our world may just have got to another lap.
    session.bypass_change_detection().rebase(&game.world);
    let game = &mut *game;
    if game.world.is_guided() && !may_go_again(game, &session) && let Some(wreck) = &mut game.wreck {
        wreck.last = true;
    }
    if !may_go_again(game, &session) && !(game.onlooker && game.world.phase == sim::Phase::Done) {
        return;
    }
    let going = going(&session);
    let seen = |id: u8| session.remotes.iter().find(|r| r.id == id);
    if controls.newly(Action::Camera) && !game.hands_off {
        next(game, &session);
    }
    if game.onlooker && game.spectates.is_none() {
        game.spectates = going.first().copied().or(session.runners.first().map(|r| r.id));
    }
    let Some(mut who) = game.spectates else { return };
    // Until the wreck is gone. Then on to somebody else, if there is anybody.
    if !going.contains(&who) && seen(who).is_none() {
        let Some(&other) = going.first() else { return };
        (who, game.spectates) = (other, Some(other));
    }
    let shot = seen(who).map(|r| {
        let x = |ahead: f32| (r.car.x + r.yaw.sin() * ahead).clamp(-HALF_ROAD + 0.6, HALF_ROAD - 0.6);
        (who, at(ROAD, x(-8.5), 3.1, r.car.s - 8.5), at(ROAD, x(6.0), 1.0, r.car.s + 6.0))
    });
    let place = session.runners.iter().find(|r| r.id == who).map(|r| r.s);
    if let Some(shot) = shot {
        game.spectated = Some(shot);
    }
    if let Some(place) = place {
        let before = game.world.base();
        game.world.look_on(place);
        // The picture is of the lap we are on by now.
        let by = (before - game.world.base()) as f32 / sim::cutup::LAP;
        if let Some((_, eye, aim)) = &mut game.spectated {
            (*eye, *aim) = (*eye - super::back() * by, *aim - super::back() * by);
        }
        session.bypass_change_detection().rebase(&game.world);
    }
}

fn paper() -> El {
    let mut el = column(2.0).fill(PANEL).edge(ACCENT);
    el.node.padding = UiRect::axes(px(16), px(8));
    el.node.border = UiRect::left(px(6));
    el
}

/// The time that is left, right beside the points, where everybody looks anyway. All of it counts, not only this run.
fn clock(left: f32) -> El {
    let mut el = paper().kids([medium("Time left", 19.0, DIM), bold(hurry::clock(left), 46.0, hurry::ink(left))]);
    let node = &mut el.node;
    (node.position_type, node.top, node.left, node.width) = (PositionType::Absolute, px(24), percent(50), px(150));
    // Clear of the widest points there can be.
    node.margin = UiRect::left(px(-355));
    el
}

/// Everybody's best run.
fn standings(game: &Game, session: &Session, room: &Room, units: Units) -> El {
    // How far along the road somebody is from whoever is in the picture.
    let here = game.spectates.and_then(|id| session.runners.iter().find(|r| r.id == id)).map_or(game.world.car.s, |r| r.s);
    let away = |id: u8| -> String {
        let there = session.runners.iter().find(|r| r.id == id && r.going && game.spectates != Some(id));
        there.map_or(String::new(), |r| units.gap(r.s - here))
    };
    let run = |id: u8| -> (u32, bool) {
        if id == room.you {
            return (game.world.points(), game.wreck.is_none());
        }
        session.runners.iter().find(|r| r.id == id).map_or((0, false), |r: &Runner| (r.points, r.going))
    };
    let mut all: Vec<_> = room.players.iter().filter(|p| p.playing).map(|p| (p, p.best.max(run(p.id).0), run(p.id).1)).collect();
    all.sort_by_key(|(p, points, _)| (std::cmp::Reverse(*points), p.id));
    let top = line(10.0).kids([medium("Best run wins", 19.0, DIM)]);
    let rows = all.into_iter().map(|(p, points, going)| {
        let ink = if going { CREAM } else { DIM };
        let name = El::new(Node { max_width: px(150), overflow: Overflow::clip(), ..default() });
        let size = if p.name.chars().count() > 11 { 15.0 } else { 21.0 };
        let name = name.kids([if p.id == room.you { bold(&p.name, size, ACCENT) } else { medium(&p.name, size, ink) }]);
        line(10.0).kids([dot(14.0, player_color(p.color)), name, spring(), medium(away(p.id), 17.0, DIM), medium(thousands(points), 21.0, ink)])
    });
    let mut el = paper().kids([top]).kids(rows);
    el.node.width = px(400);
    el
}

fn board(
    mut commands: Commands,
    (game, session, settings, controls, menu): (Res<Game>, Res<Session>, Res<Settings>, Res<Controls>, Res<Menu>),
    (fonts, key_names, time): (Res<Fonts>, Res<Labels>, Res<Time<Real>>),
    mut looked: Local<(f32, Option<u8>, Option<u32>)>,
    mut shown: Local<Option<(El, Entity)>>,
) {
    let room = in_match(&game, &session).filter(|_| !menu.open && game.intro().is_none());
    // Any change lays the whole page out again, so not in every frame.
    let now = time.elapsed_secs();
    // The clock goes with its ticks. Before the start it already says how long it will be.
    let second = session.time_left.map(|left| left.ceil() as u32);
    if room.is_some() && shown.is_some() && now < looked.0 + LOOK && (looked.1, looked.2) == (game.spectates, second) {
        return;
    }
    *looked = (now, game.spectates, second);
    let page = room.map(|room| {
        let mut side = column(0.0);
        (side.node.position_type, side.node.right, side.node.top) = (PositionType::Absolute, px(28), px(24));
        // Whoever isn't in the match has a line of their own for it: see `card::watched`.
        let watched = game.spectates.filter(|_| !game.onlooker).and_then(|id| room.players.iter().find(|p| p.id == id)).map(|p| {
            let names = Names::new(&controls, &settings, &key_names);
            let mut low = column(0.0);
            (low.node.position_type, low.node.width, low.node.bottom) = (PositionType::Absolute, percent(100), px(34));
            low.node.align_items = AlignItems::Center;
            let mut hint = vec![medium(format!("{} to go again", again(&names)), 23.0, CREAM)];
            if let Some(key) = names.one(Action::Camera).filter(|_| session.runners.iter().filter(|r| r.going).count() > 1) {
                hint.push(medium(format!("{key} for the next"), 23.0, CREAM));
            }
            low.kids([paper().kids([line(26.0).kids([bold(format!("Watching {}", p.name), 25.0, ACCENT)]).kids(hint)])])
        });
        let full = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
        El::new(full).kids([side.kids([standings(&game, &session, room, settings.units)])]).kids(session.time_left.map(clock)).kids(watched)
    });
    if shown.as_ref().map(|s| &s.0) == page.as_ref() {
        return;
    }
    if let Some((_, old)) = shown.take() {
        commands.entity(old).despawn();
    }
    if let Some(page) = page {
        let root = page.spawn(&mut commands, &fonts, None, 0.0);
        *shown = Some((page, root));
    }
}

/// The button for another run. In a match Enter opens the chat.
pub fn again(names: &Names) -> String {
    names.one(Action::Again).unwrap_or_else(|| names.confirm())
}
