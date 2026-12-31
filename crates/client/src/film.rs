//! The replay of a crash that threw the driver out. The last seconds are always kept, and
//! shown again while the driver lies in the road, from another angle each time. The world goes on in the meantime: what
//! the film shows takes its place only while a picture is drawn.

use std::collections::VecDeque;

use bevy::prelude::*;
use sim::{Body, HALF_ROAD, Life, Phase, TICK_RATE, World, wrap};

use crate::{
    Burst, Game,
    foot::Key,
    net::{Remote, Session},
    ragdoll::Falls,
    settings::Settings,
    track::at,
};

/// Seconds after the crash at which the replay begins. Until then everybody watches the
/// real thing.
pub const BEGINS: f32 = 2.3;
/// What the film shows, in seconds from the crash.
pub const FROM: f32 = -1.5;
const SLOW: (f32, f32) = (-0.2, 0.6);
pub const TO: f32 = 1.6;
/// How fast it goes around the crash, and after it.
const PACE: (f32, f32) = (0.35, 0.9);
/// Steps between two pictures of the film. The rest is blended.
const EVERY: u32 = TICK_RATE / 60;

#[derive(Clone)]
pub struct Frame {
    pub world: World,
    pub remotes: Vec<Remote>,
}

impl Frame {
    /// With everybody who was thrown out for good where they were seen to fly.
    pub fn as_seen(mut self, falls: &Falls) -> Self {
        let w = &mut self.world;
        w.foot = w.foot.map(|f| falls.lies(Key::Me, &f, w.life).unwrap_or(f));
        for r in &mut self.remotes {
            r.foot = r.foot.map(|f| falls.lies(Key::Player(r.id), &f, r.life).unwrap_or(f));
        }
        self
    }
}

/// Eye, what it looks at, and how wide.
pub type Shot = (Vec3, Vec3, f32);

/// A world that is drawn in the place of the real one: a clip, or the replay of the crash at this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Take {
    Clip(u32),
    Replay(u32),
}

/// What a system remembers of the real round, put aside while another world is drawn. Otherwise it takes the older
/// clock there for a new round, and again when the real one is back.
pub struct Aside<T> {
    take: Option<Take>,
    real: Option<T>,
}

impl<T> Default for Aside<T> {
    fn default() -> Self {
        Self { take: None, real: None }
    }
}

impl<T: Default> Aside<T> {
    /// Call it in every frame, before anything looks at `now` or returns. Every take begins with an empty memory.
    /// True if it is another one from here on, so that whatever is drawn from it has to follow.
    pub fn turn(&mut self, take: Option<Take>, now: &mut T) -> bool {
        if take == self.take {
            return false;
        }
        let was = std::mem::take(now);
        if self.take.is_none() {
            self.real = Some(was);
        }
        if take.is_none() && let Some(real) = self.real.take() {
            *now = real;
        }
        self.take = take;
        true
    }
}

#[derive(Default)]
pub struct Film {
    frames: VecDeque<Frame>,
    /// The real world, while a picture of the film is drawn.
    live: Option<Frame>,
    shot: Option<Shot>,
    /// Where the camera is, for the crash at this step.
    stand: Option<(u32, Stand)>,
    /// How far the film was in the last picture.
    shown: f32,
    /// The crash itself is in this picture.
    pub struck: bool,
    /// A clip is being drawn, which has more in it than this film, and which one: see `clips`.
    clip: Option<u32>,
    /// The camera is about to be somewhere else, and must not glide there.
    pub cut: bool,
}

impl Film {
    /// The camera, while the film is running.
    pub fn shot(&self) -> Option<Shot> {
        self.shot
    }

    pub fn is_rolling(&self) -> bool {
        self.shot.is_some() || self.is_clip()
    }

    /// It jumps back and forth in time, so nothing that adds up over time goes by it.
    pub fn is_replay(&self) -> bool {
        self.is_rolling() && !self.is_clip()
    }

    pub fn is_clip(&self) -> bool {
        self.clip.is_some()
    }

    /// Which world stands in for the real one in this picture: see [`Aside`].
    pub fn take(&self) -> Option<Take> {
        self.clip().or_else(|| self.stand.as_ref().filter(|_| self.is_replay()).map(|(crash, _)| Take::Replay(*crash)))
    }

    /// The same for what goes by the real world in a replay, or stands still in it.
    pub fn clip(&self) -> Option<Take> {
        self.clip.map(Take::Clip)
    }

    /// For a picture of the clip with this number. Without a shot the camera follows the car.
    pub fn for_clip(number: u32, shot: Option<Shot>, cut: bool) -> Self {
        Self { shot, clip: Some(number), cut, ..default() }
    }

    fn keep(&mut self, world: &World, remotes: &[Remote], falls: &Falls) {
        let now = world.tick;
        let steps = |seconds: f32| (seconds * TICK_RATE as f32) as u32;
        // All there: the rest of the time it is only watched.
        if matches!(world.life, Life::Dying(since) if now > since + steps(TO) + EVERY) {
            return;
        }
        if self.frames.back().is_some_and(|f| now < f.world.tick || now > f.world.tick + 2 * TICK_RATE) {
            self.frames.clear();
        }
        if self.frames.back().is_some_and(|f| now < f.world.tick + EVERY) {
            return;
        }
        let from = match world.life {
            Life::Dying(since) => since,
            _ => now,
        };
        while self.frames.get(1).is_some_and(|f| f.world.tick + steps(-FROM) < from) {
            self.frames.pop_front();
        }
        self.frames.push_back(Frame { world: world.clone(), remotes: remotes.to_vec() }.as_seen(falls));
    }

    /// Everything as it was at this step, somewhere between two frames.
    fn picture(&self, tick: f32) -> Option<Frame> {
        let after = self.frames.iter().position(|f| f.world.tick as f32 > tick).unwrap_or(self.frames.len() - 1);
        let (a, b) = (self.frames.get(after.saturating_sub(1))?, self.frames.get(after)?);
        let apart = b.world.tick.saturating_sub(a.world.tick).max(1) as f32;
        Some(blend(a, b, ((tick - a.world.tick as f32) / apart).clamp(0.0, 1.0)))
    }
}

/// What says who somebody is, on anything that stands in the world. A clip may be shown to anybody, so it isn't in there.
#[derive(Component)]
pub struct Named;

pub fn hide_names(game: Res<Game>, mut all: Query<&mut Visibility, With<Named>>) {
    let shown = if game.film.is_clip() { Visibility::Hidden } else { Visibility::Inherited };
    for mut it in &mut all {
        it.set_if_neq(shown);
    }
}

/// How far the film is, `t` seconds after it began.
fn reel(t: f32) -> f32 {
    let normal = SLOW.0 - FROM;
    let slow = (SLOW.1 - SLOW.0) / PACE.0;
    if t < normal {
        FROM + t
    } else if t < normal + slow {
        SLOW.0 + (t - normal) * PACE.0
    } else {
        (SLOW.1 + (t - normal - slow) * PACE.1).min(TO)
    }
}

pub fn blend(a: &Frame, b: &Frame, t: f32) -> Frame {
    let mix = |a: f32, b: f32| a + (b - a) * t;
    let turn = |a: f32, b: f32| a + wrap(b - a) * t;
    // On the dirt track the same place may have got another number in between.
    let road = a.world.road;
    let place = |a: &mut sim::Vec3, b: &sim::Vec3| {
        (a.x, a.s) = road.near(a.x, a.s, b.s);
        // Whatever was put somewhere else did not fly there.
        if (b.s - a.s).abs() < 8.0 {
            *a = sim::Vec3 { x: mix(a.x, b.x), y: mix(a.y, b.y), s: mix(a.s, b.s) };
        }
    };
    let walk = |a: &mut Option<sim::Walker>, b: &Option<sim::Walker>| {
        if let (Some(a), Some(b)) = (a, b) {
            (a.x, a.s) = road.near(a.x, a.s, b.s);
            (a.x, a.y, a.s, a.yaw) = (mix(a.x, b.x), mix(a.y, b.y), mix(a.s, b.s), turn(a.yaw, b.yaw));
        }
    };
    let body = |a: &mut Body, b: &Body| {
        (a.x, a.s) = road.near(a.x, a.s, b.s);
        if (b.s - a.s).abs() < 8.0 {
            (a.x, a.y, a.s, a.yaw) = (mix(a.x, b.x), mix(a.y, b.y), mix(a.s, b.s), turn(a.yaw, b.yaw));
        }
    };
    let (mut w, next) = (a.world.clone(), &b.world);
    w.time = mix(w.time, next.time);
    (w.car.x, w.car.s) = road.near(w.car.x, w.car.s, next.car.s);
    if (next.car.s - w.car.s).abs() < 8.0 && w.foot.is_none() == next.foot.is_none() {
        (w.car.x, w.car.s) = (mix(w.car.x, next.car.x), mix(w.car.s, next.car.s));
        (w.car.yaw, w.car.drift) = (turn(w.car.yaw, next.car.yaw), turn(w.car.drift, next.car.drift));
        let (from, to) = (w.car.balance(), next.car.balance());
        // On the ground it turns around a tire, and in the air around itself, so there is nothing between the two.
        if from.flying == to.flying {
            w.car.balance_at(mix(from.lean, to.lean), turn(from.pitch, to.pitch));
        }
        if (next.car.fall.y - w.car.fall.y).abs() < 3.0 {
            w.car.fall.y = mix(w.car.fall.y, next.car.fall.y);
            crate::tumbling::between(&mut w.car, &next.car, t);
        }
    }
    walk(&mut w.foot, &next.foot);
    place(&mut w.ball.pos, &next.ball.pos);
    for (a, b) in w.guests.iter_mut().zip(&next.guests) {
        place(&mut a.ball.pos, &b.ball.pos);
    }
    for (a, b) in w.loose.iter_mut().zip(&next.loose).filter(|(a, b)| a.vehicle == b.vehicle) {
        body(&mut a.body, &b.body);
        a.roll = a.roll + wrap(b.roll - a.roll) * t;
    }
    let mut remotes = a.remotes.clone();
    for (a, b) in remotes.iter_mut().zip(&b.remotes).filter(|(a, b)| a.id == b.id) {
        place(&mut a.car, &b.car);
        (a.yaw, a.drift) = (turn(a.yaw, b.yaw), turn(a.drift, b.drift));
        (a.lean, a.pitch) = crate::tumbling::mix((a.lean, a.pitch), (b.lean, b.pitch), t);
        a.up = mix(a.up, b.up);
        walk(&mut a.foot, &b.foot);
    }
    Frame { world: w, remotes }
}

/// Swaps the film in for the real world, and says where to look from.
pub fn show(mut game: ResMut<Game>, mut session: ResMut<Session>, settings: Res<Settings>, falls: Res<Falls>) {
    let game = &mut *game;
    let film = &mut game.film;
    (film.shot, film.struck, film.cut) = (None, false, false);
    if game.backdrop || game.world.phase != Phase::Playing {
        return;
    }
    film.keep(&game.world, &session.remotes, &falls);
    let Life::Dying(since) = game.world.life else {
        film.shown = FROM;
        return;
    };
    let age = game.world.tick.saturating_sub(since) as f32 / TICK_RATE as f32 - BEGINS;
    // Joined in the middle of it, or the server told us late.
    let has_crash = film.frames.front().is_some_and(|f| f.world.tick <= since);
    if age < 0.0 || !has_crash {
        return;
    }
    let now = reel(age);
    let Some(picture) = film.picture(since as f32 + now * TICK_RATE as f32) else { return };
    let calm = settings.effects.strength() < 1.0;
    if film.stand.as_ref().is_none_or(|(crash, _)| *crash != since) {
        let last = film.stand.as_ref().map(|(_, stand)| stand.angle);
        film.stand = Some((since, Stand::choose(&film.frames, since, calm, last)));
    }
    film.shot = film.stand.as_ref().map(|(_, stand)| stand.shot(&picture.world, now));
    film.struck = film.shown < 0.0 && now >= 0.0;
    film.shown = now;
    if film.struck {
        game.bursts.push(Burst::Crash);
    }
    let world = std::mem::replace(&mut game.world, picture.world);
    let remotes = std::mem::replace(&mut session.remotes, picture.remotes);
    game.film.live = Some(Frame { world, remotes });
}

/// Back to the real world, before anything else happens in it.
pub fn put_back(mut game: ResMut<Game>, mut session: ResMut<Session>) {
    if let Some(live) = game.bypass_change_detection().film.live.take() {
        game.world = live.world;
        session.remotes = live.remotes;
    }
}

/// Where a crash can be filmed from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Angle {
    /// By somebody at the side of the road.
    Side,
    /// From the asphalt, with the driver coming at it.
    Low,
    /// From a crane behind them.
    High,
    /// Right behind them, all the way.
    Behind,
    /// Going around them.
    Around,
}

const ANGLES: [Angle; 5] = [Angle::Side, Angle::Low, Angle::High, Angle::Behind, Angle::Around];
/// How often something may be in the way, of the about 30 looks that `hidden` takes.
const GLIMPSES: usize = 3;

pub struct Stand {
    angle: Angle,
    /// Of the angles that stand still.
    eye: sim::Vec3,
    /// Which way they fly along the road, and the side of it with more room.
    way: f32,
    side: f32,
    /// With reduced effects it stands still, looks here and doesn't zoom.
    fixed: Option<Vec3>,
}

impl Stand {
    /// Not the same as the `last` one if there is a choice, and only those that see it all.
    pub fn choose(frames: &VecDeque<Frame>, since: u32, calm: bool, last: Option<Angle>) -> Self {
        let side = Self::beside(frames, since, calm);
        if calm {
            return side;
        }
        let end = &frames[frames.len() - 1].world;
        let (from, to) = (victim(&frames.iter().find(|f| f.world.tick >= since).unwrap_or(&frames[0]).world), victim(end));
        let road = end.road;
        let stands = ANGLES.map(|angle| {
            let (x, y, s) = match angle {
                Angle::Low => (to.x + side.side * 1.3, 0.5, if side.way > 0.0 { from.s.max(to.s) } else { from.s.min(to.s) } + side.way * 5.0),
                Angle::High => (from.x + side.side * 3.0, 9.0, from.s - side.way * 9.0),
                _ => (side.eye.x, side.eye.y, side.eye.s),
            };
            let y = road.ceiling(s).map_or(y, |top| y.min(top - 0.7));
            Self { angle, eye: over(road, x, y, s), ..side }
        });
        let clear: Vec<&Self> = stands.iter().filter(|s| Some(s.angle) != last && s.hidden(frames, since) <= GLIMPSES).collect();
        // As good as rolling dice.
        match clear.get(since as usize / 7 % clear.len().max(1)) {
            Some(stand) => Self { ..**stand },
            None => side,
        }
    }

    /// Goes along with a car that drives on, which would only be a dot in the distance from anywhere else.
    /// None if there is too much in the way on both sides.
    pub fn along(frames: &VecDeque<Frame>, since: u32) -> Option<Self> {
        let first = Self { angle: Angle::Around, ..Self::beside(frames, since, false) };
        let other = Self { side: -first.side, ..first };
        [first, other].into_iter().find(|s| s.hidden(frames, since) <= GLIMPSES)
    }

    fn beside(frames: &VecDeque<Frame>, since: u32, calm: bool) -> Self {
        let near = |f: &&Frame| f.world.tick >= since;
        let crash = frames.iter().find(near).unwrap_or(&frames[0]);
        let last = &frames[frames.len() - 1].world;
        let road = last.road;
        let (mut from, to) = (victim(&crash.world), victim(last));
        (from.x, from.s) = road.near(from.x, from.s, to.s);
        let way = if (to.s - from.s).abs() < 3.0 { crash.world.car.yaw.cos().signum() } else { (to.s - from.s).signum() };
        let s = if way > 0.0 { from.s.max(to.s) } else { from.s.min(to.s) } + way * 7.0;
        // Across the road from it, when it all has to fit in one picture.
        let s = if calm { from.s + way * 11.0 } else { s };
        let side: f32 = if to.x > 0.0 { -1.0 } else { 1.0 };
        // Beside it if a truck would hide it, and over the traffic if that isn't enough.
        let beside = if calm { s } else { from.s + way * 5.0 };
        let spots = [(s, 2.6), (beside, 2.6), (s, 5.0), (beside, 5.0)].into_iter().flat_map(|(s, y)| {
            let y: f32 = road.ceiling(s).map_or(y, |top| y.min(top - 0.7));
            [side, -side].map(|side| over(road, side * (HALF_ROAD - 0.7), y, s))
        });
        let fixed = calm.then(|| at(road, from.x, 2.0 + from.y, s));
        let stands: Vec<_> = spots.map(|eye| Self { angle: Angle::Side, eye, way, side, fixed }).collect();
        let best = (0..stands.len()).min_by_key(|&i| stands[i].hidden(frames, since)).unwrap_or(0);
        Self { ..stands[best] }
    }

    /// How often something is in the way, from just before the crash on. Being in a car itself is worse than all of that.
    fn hidden(&self, frames: &VecDeque<Frame>, since: u32) -> usize {
        let around = frames.iter().filter(|f| f.world.tick + TICK_RATE / 4 >= since).step_by(4);
        around.map(|f| {
            let eye = self.eye(&f.world, (f.world.tick as f32 - since as f32) / TICK_RATE as f32);
            if is_inside(&f.world, &eye) { 100 } else { usize::from(is_hidden(&f.world, &eye, &victim(&f.world))) }
        }).sum()
    }

    /// Where the camera is, `t` seconds after the crash.
    fn eye(&self, w: &World, t: f32) -> sim::Vec3 {
        let p = victim(w);
        let (x, y, s) = match self.angle {
            Angle::Side | Angle::Low => return self.eye,
            // It comes down a little and after them.
            Angle::High => {
                let share = ((t - FROM) / (TO - FROM)).clamp(0.0, 1.0);
                (self.eye.x, self.eye.y - 2.5 * share, self.eye.s + self.way * 4.0 * share)
            }
            Angle::Behind => (p.x + self.side * 0.8, p.y + 2.6, p.s - self.way * 6.5),
            Angle::Around => {
                let turn = 0.9 + 1.0 * (t - FROM) / (TO - FROM) * std::f32::consts::PI * 0.7;
                (p.x + self.side * 6.5 * turn.sin(), p.y + 1.7, p.s - self.way * 6.5 * turn.cos())
            }
        };
        let y = w.road.ceiling(s).map_or(y, |top| y.min(top - 0.7));
        let x = w.road.keep_in(x, s, 0.7);
        sim::Vec3 { x, y: y.max(w.road.floor(x, s) + 0.5), s }
    }

    pub fn shot(&self, w: &World, t: f32) -> Shot {
        let eye = self.eye(w, t);
        let eye = at(w.road, eye.x, eye.y, eye.s);
        if let Some(aim) = self.fixed {
            return (eye, aim, 46.0);
        }
        let p = victim(w);
        let aim = at(w.road, p.x, p.y, p.s);
        // Closer once there is only a person to look at.
        let high = if w.foot.is_some() { 3.8 } else { 5.0 };
        let wide = 2.0 * (high / eye.distance(aim).max(1.0)).atan().to_degrees();
        (eye, aim, wide.clamp(16.0, 58.0))
    }
}

/// Who the film is about: the car, until the driver leaves it.
fn victim(w: &World) -> sim::Vec3 {
    let foot = w.foot.map(|f| sim::Vec3 { x: f.x, y: f.y + 0.7, s: f.s });
    let high = if w.road.tumbles() { w.car.fall.y.max(w.road.floor(w.car.x, w.car.s)) } else { 0.0 };
    foot.unwrap_or(sim::Vec3 { x: w.car.x, y: high + 0.8, s: w.car.s })
}

/// So high over the ground there, and not in a wall.
fn over(road: sim::Road, x: f32, y: f32, s: f32) -> sim::Vec3 {
    let x = road.keep_in(x, s, 0.7);
    sim::Vec3 { x, y: y + road.floor(x, s), s }
}

/// Whether that is in a vehicle or right in front of it, also in their own.
fn is_inside(w: &World, eye: &sim::Vec3) -> bool {
    /// As much room as the lens needs.
    const ROOM: f32 = 0.6;
    let own = w.foot.is_none().then(|| (w.car.body(), w.car.kind.spec().height));
    let others = w.traffic.vehicles.iter().enumerate().filter_map(|(i, v)| Some((w.anywhere(i as u32)?, v.kind.size().1)));
    others.chain(own).filter(|(b, _)| (b.s - eye.s).abs() < 15.0).any(|(b, tall)| {
        let ((sin, cos), (dx, ds)) = (b.yaw.sin_cos(), (eye.x - b.x, eye.s - b.s));
        eye.y < b.y + tall + ROOM
            && (dx * cos - ds * sin).abs() < b.half_width + ROOM
            && (dx * sin + ds * cos).abs() < b.half_length + ROOM
    })
}

/// Whether some vehicle stands between these two.
fn is_hidden(w: &World, eye: &sim::Vec3, to: &sim::Vec3) -> bool {
    let vehicles = &w.traffic.vehicles;
    let near = (0..vehicles.len())
        .filter_map(|i| Some((w.vehicle(i)?, vehicles[i].kind.size().1)))
        .filter(|(b, _)| (b.s - eye.s).abs() < 80.0);
    near.into_iter().any(|(b, tall)| {
        let (sin, cos) = b.yaw.sin_cos();
        // Not the end, where the car stands that they flew out of.
        (0..15).any(|i| {
            let t = i as f32 / 16.0;
            let (x, y, s) = (eye.x + (to.x - eye.x) * t, eye.y + (to.y - eye.y) * t, eye.s + (to.s - eye.s) * t);
            let (dx, ds) = (x - b.x, s - b.s);
            y < b.y + tall
                && (dx * cos - ds * sin).abs() < b.half_width + 0.4
                && (dx * sin + ds * cos).abs() < b.half_length + 0.4
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::Input;

    #[test]
    fn a_name_is_not_in_a_clip_and_back_right_after_it() {
        let mut app = App::new();
        app.insert_resource(Game::new(default(), default(), false)).add_systems(Update, hide_names);
        let name = app.world_mut().spawn((Named, Visibility::default())).id();
        for clip in [false, true, false] {
            app.world_mut().resource_mut::<Game>().film = if clip { Film::for_clip(0, None, false) } else { Film::default() };
            app.update();
            assert_eq!(*app.world().get::<Visibility>(name).unwrap() == Visibility::Hidden, clip);
        }
    }

    #[test]
    fn what_was_remembered_of_the_real_round_is_back_after_every_clip_and_replay() {
        let (mut aside, mut now) = (Aside::default(), vec!["real"]);
        let (first, second) = (Some(Take::Clip(1)), Some(Take::Clip(2)));
        assert!(!aside.turn(None, &mut now) && now == ["real"]);
        // The second one comes right after the first.
        for take in [first, second, None, Some(Take::Replay(500)), None] {
            assert!(aside.turn(take, &mut now) && !aside.turn(take, &mut now), "{take:?}");
            assert_eq!(now, if take.is_none() { vec!["real"] } else { vec![] }, "{take:?}");
            if take.is_some() {
                now.push("made up");
            }
        }
    }

    /// The film stands in for the real world, which must go on as if there were none.
    #[test]
    fn a_replay_leaves_the_real_world_alone() {
        let mut app = App::new();
        app.insert_resource(Game::new(default(), default(), false))
            .init_resource::<Session>()
            .init_resource::<Settings>()
            .init_resource::<Falls>()
            .add_systems(Update, show)
            .add_systems(Last, put_back);
        let mut twin = app.world().resource::<Game>().world.clone();
        let (mut events, mut seen) = (Vec::new(), 0);
        for i in 0..1300 {
            let game = &mut *app.world_mut().resource_mut::<Game>();
            for w in [&mut game.world, &mut twin] {
                w.phase = Phase::Playing;
                if i == 500 {
                    w.car.speed = 60.0;
                    w.be_dead(1, &mut events);
                }
                (0..4).for_each(|_| w.step(Input::default(), &mut events));
            }
            app.world_mut().run_schedule(Update);
            let game = app.world().resource::<Game>();
            if game.film.is_rolling() {
                seen += 1;
                assert!(game.world.tick < twin.tick);
            }
            app.world_mut().run_schedule(Last);
            let now = &app.world().resource::<Game>().world;
            assert_eq!((now.tick, now.time, now.car.s, now.life), (twin.tick, twin.time, twin.car.s, twin.life));
        }
        assert!(seen > 200 && twin.life == Life::Alive, "{seen}");
        assert_eq!(format!("{twin:?}"), format!("{:?}", app.world().resource::<Game>().world));
    }
}
