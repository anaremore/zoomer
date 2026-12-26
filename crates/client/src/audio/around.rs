//! Where the other players are, as heard from where we are: their engines, horns and voices.
//!
//! Directions are those of the picture, so somebody on the right of it is heard on the right.
//! Distances are along the road, like those by which the server decides who hears whom.

use bevy::prelude::*;
use protocol::{Hear, LOUDSPEAKER};
use sim::Life;

use super::{
    players::{OTHERS, Other},
    voices::{Place, Speaker},
};
use crate::{
    Game,
    emotes::Emotes,
    garage, highway,
    net::{Player, Remote, Room, Session, Status},
    track,
    voice::Voice,
};

/// Where we listen.
pub struct Ear {
    at: Vec3,
    /// Across and along the road.
    spot: Vec2,
    /// Over the ground. The y of these three is z in the world.
    right: Vec2,
    ahead: Vec2,
    speed: Vec2,
    /// As in `Place`.
    shut: f32,
}

/// Whether a car is closed: the windows are down while it stands or rolls.
fn shut(kind: sim::CarKind, on_foot: bool, speed: f32) -> f32 {
    if on_foot || garage::roofless(kind) { 0.0 } else { ((speed.abs() - 4.0) / 1.0).clamp(0.0, 1.0) }
}

/// Over the ground, from how fast somebody goes across and along the road.
fn over_ground(road: sim::Road, s: f32, across: f32, along: f32) -> Vec2 {
    let v = track::facing(road, s, 0.0) * Vec3::new(across, 0.0, -along);
    Vec2::new(v.x, v.z)
}

/// The robber, while the police don't know where they are and we are one of them.
pub fn hidden(game: &Game) -> Option<u8> {
    game.world.chase.filter(|c| !c.in_sight && !game.onlooker && !game.world.is_robber()).map(|c| c.robber)
}

/// Whether something done to a vehicle this far away must be silent, as it may be the robber who does it.
/// Swapping cars hides them from `WATCHED` on, but the word of that comes after the noise.
pub fn hushed(game: &Game, vehicle: u32, away: f32) -> bool {
    let w = &game.world;
    let ours = w.ride == vehicle || w.foot.is_some_and(|f| matches!(f.act, sim::Act::Entering(v, _) if v == vehicle));
    let far = w.chase.is_some() && !game.onlooker && !w.is_robber() && away > sim::chase::WATCHED;
    !ours && (far || hidden(game).is_some())
}

/// Whom we go along with, while we watch somebody.
fn watched<'a>(game: &Game, session: &'a Session) -> Option<&'a Remote> {
    game.spectates.and_then(|id| session.remotes.iter().find(|r| r.id == id))
}

impl Ear {
    /// `right` is to the right in the picture, in the world.
    pub fn new(game: &Game, session: &Session, right: Vec3) -> Self {
        let w = &game.world;
        let (spot, across, along, shut) = match (watched(game, session), w.foot) {
            (Some(r), _) => (Vec2::new(r.car.x, r.car.s), r.velocity.0, r.velocity.1, shut(r.kind, r.foot.is_some(), r.car_speed)),
            (None, Some(f)) => (Vec2::new(f.x, f.s), f.vx, f.vs, 0.0),
            (None, None) => (Vec2::new(w.car.x, w.car.s), w.car.velocity_x(), w.car.velocity_s(), shut(w.car.kind, false, w.car.speed)),
        };
        // While the camera shows something off, voices would only fly about our heads.
        let shows = game.intro().is_some() || game.ending().is_some() || game.film.is_rolling() || game.guest.is_some() || game.wreck.is_some() && game.spectates.is_none();
        let right = if shows { track::facing(w.road, spot.y, 0.0) * Vec3::X } else { right };
        let right = Vec2::new(right.x, right.z).normalize_or(Vec2::X);
        Self {
            at: track::at(w.road, spot.x, 0.0, spot.y),
            spot,
            right,
            ahead: Vec2::new(right.y, -right.x),
            speed: over_ground(w.road, spot.y, across, along),
            shut,
        }
    }

    /// To the right and ahead, and how fast those grow.
    fn place(&self, road: sim::Road, r: &Remote) -> (Vec2, Vec2) {
        let turn = |v: Vec2| Vec2::new(v.dot(self.right), v.dot(self.ahead));
        let far = self.spot.distance(Vec2::new(r.car.x, r.car.s));
        let way = track::at(road, r.car.x, 0.0, r.car.s) - self.at;
        let way = Vec2::new(way.x, way.z).normalize_or_zero();
        let speed = over_ground(road, r.car.s, r.velocity.0, r.velocity.1) - self.speed;
        (turn(way) * far, turn(speed))
    }

    /// The other players' cars.
    pub fn others(&self, game: &Game, session: &Session) -> [Option<Other>; OTHERS] {
        let w = &game.world;
        let hidden = hidden(game);
        std::array::from_fn(|i| {
            // They sound like anybody else on the road then: see `nearest`.
            let r = session.remotes.get(i).filter(|r| hidden != Some(r.id))?;
            let (place, moves) = self.place(w.road, r);
            let player = session.room.iter().flat_map(|room| &room.players).find(|p| p.id == r.id);
            Some(Other {
                id: r.id,
                car: r.kind,
                bought: player.map_or(0, |p| p.wear.horn()),
                speed: r.car_speed,
                boosting: r.boosting,
                crashed: r.crashed,
                horn: r.horn,
                siren: r.siren,
                dx: place.x,
                ds: place.y,
                moves: moves.into(),
            })
        })
    }

    /// Everyone else in the room, and where their voices come from.
    pub fn speakers(&self, game: &Game, session: &Session, voice: &Voice, emotes: &Emotes) -> [Option<Speaker>; OTHERS] {
        let Some(room) = &session.room else { return default() };
        let mut others = room.players.iter().filter(|p| p.id != room.you && p.connected && !p.bot);
        std::array::from_fn(|_| {
            let p = others.next()?;
            let loud = emotes.other(p.id).is_some_and(|s| s.emote == LOUDSPEAKER);
            let place = self.voice_of(p, room, game, session, loud);
            Some(Speaker { id: p.id, gain: voice.gain(p.id), place })
        })
    }

    /// None if it doesn't matter where they are: in the lobby, at the results, with All talk, and for those who only
    /// watch. What the server lets us hear of them is all there is to hear then.
    fn voice_of(&self, p: &Player, room: &Room, game: &Game, session: &Session, loud: bool) -> Option<Place> {
        let nearby = room.hear == Hear::Nearby;
        if session.status != Status::Playing || room.hear == Hear::All || looks_on(p, game, session) || nearby && we_look_on(room, game, session) {
            return None;
        }
        let w = &game.world;
        // Nothing may tell the police where the robber is, unless they shout it from their roof.
        let secret = w.chase.is_some_and(|c| c.robber == p.id) && !game.onlooker && !loud;
        // The police share a radio, whatever the host chose.
        let radio = !nearby || w.chase.is_some() && !w.is_robber();
        // Whoever can't be seen for the moment is far away.
        let gone = Place { ahead: 10_000.0, radio, secret, ..default() };
        let Some(r) = session.remotes.iter().find(|r| r.id == p.id) else { return Some(gone) };
        // A crash somewhere on the screen just as the voice breaks up would show which car it is.
        let crash = (!w.is_meet() && hidden(game) != Some(p.id)).then_some(r.crash);
        if secret {
            return Some(Place { crash, ..gone });
        }
        let (place, moves) = self.place(w.road, r);
        let on_foot = r.foot.is_some() || r.life != Life::Alive;
        Some(Place {
            right: place.x,
            ahead: place.y,
            moves: moves.into(),
            // The horns are outside.
            shut: self.shut + if loud { 0.0 } else { shut(r.kind, on_foot, r.car_speed) },
            roof: (roof(w, self.spot.y) + roof(w, r.car.s)) / 2.0,
            radio,
            secret,
            loud,
            crash,
        })
    }
}

/// How much of a roof there is over the road here, 0..1. It comes on over some 25 m.
fn roof(w: &sim::World, s: f32) -> f32 {
    let share = |under: &dyn Fn(f32) -> bool| (-2..=2).filter(|i| under(s + *i as f32 * 6.0)).count() as f32 / 5.0;
    match w.road {
        sim::Road::CutUp => share(&|s| highway::has_roof(w, s)),
        // Its sides are open.
        road => share(&|s| road.ceiling(s).is_some()) * 0.6,
    }
}

/// Somebody who isn't on the road any more, or hasn't been in this match.
fn looks_on(p: &Player, game: &Game, session: &Session) -> bool {
    // On the endless highway they are gone once their wreck is.
    let cleared = || game.world.is_cut_up() && session.runners.iter().any(|r| r.id == p.id && !r.going) && !session.remotes.iter().any(|r| r.id == p.id);
    !p.playing || p.result.is_some() || cleared()
}

fn we_look_on(room: &Room, game: &Game, session: &Session) -> bool {
    session.watching || game.world.is_cut_up() && game.spectates.is_some() || room.players.iter().any(|p| p.id == room.you && looks_on(p, game, session))
}

/// Who hears us, in words for the mark that says we are being heard. The server decides, by the same rules.
pub fn who_hears(game: &Game, session: &Session, voice: &Voice, emotes: &Emotes) -> String {
    let (loud, reach) = if emotes.is_loud() { ("Loudspeaker: ", protocol::LOUD) } else { ("", protocol::EARSHOT) };
    let hears = hearers(game, session, voice, reach);
    if loud.is_empty() { hears } else { format!("{loud}{}{}", hears[..1].to_lowercase(), &hears[1..]) }
}

fn hearers(game: &Game, session: &Session, voice: &Voice, reach: f32) -> String {
    let Some(room) = &session.room else { return "Nobody hears you".into() };
    let hear = if session.status == Status::Playing { room.hear } else { Hear::Natural };
    let me = room.players.iter().find(|p| p.id == room.you);
    let ours = we_look_on(room, game, session);
    let here = game.world.foot.map_or(game.world.car.s, |f| f.s);
    let near = |id: u8| session.remotes.iter().any(|r| r.id == id && (r.car.s - here).abs() < reach);
    let robber = game.world.chase.map(|c| c.robber).filter(|_| !ours);
    let hears = |p: &Player| match hear {
        Hear::Natural | Hear::All => true,
        Hear::Nearby if ours => looks_on(p, game, session),
        // Everybody but the robber has a radio.
        Hear::Nearby => (robber.is_some_and(|r| r != p.id) || near(p.id)) && !looks_on(p, game, session),
        Hear::Off => !p.playing && me.is_some_and(|me| !me.playing),
    };
    let people = || room.players.iter().filter(|p| p.id != room.you && p.connected && !p.bot && !voice.silenced.contains(&p.id));
    // Counting the robber would tell the police whether they are near.
    let maybe = |p: &Player| hear == Hear::Nearby && robber == Some(p.id) && !looks_on(p, game, session);
    let sure = people().filter(|p| !maybe(p) && hears(p)).count();
    let all = sure == room.players.iter().filter(|p| p.id != room.you && p.connected && !p.bot).count();
    match (sure, people().any(maybe)) {
        (0, true) => "The robber hears you if near".into(),
        (1, true) => "1 hears you, the robber if near".into(),
        (n, true) => format!("{n} hear you, the robber if near"),
        (0, false) => "Nobody hears you".into(),
        _ if all => "Everyone hears you".into(),
        (1, false) => "1 hears you".into(),
        (n, false) => format!("{n} hear you"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::Road;

    fn ear(right: Vec3, along: f32) -> Ear {
        let right = Vec2::new(right.x, right.z);
        Ear { at: track::at(Road::LongDrive, 0.0, 0.0, 100.0), spot: Vec2::new(0.0, 100.0), right, ahead: Vec2::new(right.y, -right.x), speed: over_ground(Road::LongDrive, 100.0, 0.0, along), shut: 0.0 }
    }

    #[test]
    fn everybody_is_heard_where_the_picture_shows_them() {
        // In the lane to the left, 30 m ahead, and coming towards us.
        let them = Remote { car: sim::Vec3 { x: -4.0, y: 0.0, s: 130.0 }, velocity: (0.0, -30.0), ..default() };
        let (place, moves) = ear(track::facing(Road::LongDrive, 100.0, 0.0) * Vec3::X, 30.0).place(Road::LongDrive, &them);
        assert!(place.x < -3.0 && place.y > 29.0 && (moves.y + 60.0).abs() < 1.0, "{place} {moves}");
        // The camera looks back: now they are behind us on the right, and still come closer.
        let (place, moves) = ear(track::facing(Road::LongDrive, 100.0, 0.0) * Vec3::NEG_X, 30.0).place(Road::LongDrive, &them);
        assert!(place.x > 3.0 && place.y < -29.0 && place.dot(moves) < 0.0, "{place} {moves}");
    }

    #[test]
    fn the_tunnel_is_at_the_end_of_a_lap_and_goes_on_into_the_next() {
        let mut w = sim::World::with_mode(1, 30.0, sim::Mode::Race).with_road(Road::CutUp);
        let roofs = |w: &sim::World| [100.0, 2000.0, 3900.0, sim::cutup::LAP + 100.0].map(|s| roof(w, s));
        assert_eq!(roofs(&w), [0.0, 0.0, 1.0, 1.0], "the first lap begins in the open");
        w.phase = sim::Phase::Done;
        w.look_on(sim::cutup::LAP * 1.5);
        assert_eq!((w.base() > 0, roofs(&w)), (true, [1.0, 0.0, 1.0, 1.0]));
    }
}
