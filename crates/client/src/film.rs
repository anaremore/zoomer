//! The replay of a crash that threw the driver out. The last seconds are always kept, and
//! shown again while the driver lies in the road. The world goes on in the meantime: what
//! the film shows takes its place only while a picture is drawn.

use std::collections::VecDeque;

use bevy::prelude::*;
use sim::{Body, HALF_ROAD, Life, Phase, TICK_RATE, World, wrap};

use crate::{
    Burst, Game,
    net::{Remote, Session},
    settings::Settings,
    track::at,
};

/// Seconds after the crash at which the replay begins. Until then everybody watches the
/// real thing.
pub const BEGINS: f32 = 2.3;
/// What the film shows, in seconds from the crash.
const FROM: f32 = -1.5;
const SLOW: (f32, f32) = (-0.2, 0.6);
const TO: f32 = 1.6;
/// How fast it goes around the crash, and after it.
const PACE: (f32, f32) = (0.35, 0.9);
/// Steps between two pictures of the film. The rest is blended.
const EVERY: u32 = TICK_RATE / 60;

struct Frame {
    world: World,
    remotes: Vec<Remote>,
}

/// Eye, what it looks at, and how wide.
pub type Shot = (Vec3, Vec3, f32);

#[derive(Default)]
pub struct Film {
    frames: VecDeque<Frame>,
    /// The real world, while a picture of the film is drawn.
    live: Option<Frame>,
    shot: Option<Shot>,
    /// Where the camera stands, for the crash at this step.
    stand: Option<(u32, Stand)>,
    /// How far the film was in the last picture.
    shown: f32,
    /// The crash itself is in this picture.
    pub struck: bool,
}

impl Film {
    /// The camera, while the film is running.
    pub fn shot(&self) -> Option<Shot> {
        self.shot
    }

    pub fn is_rolling(&self) -> bool {
        self.shot.is_some()
    }

    fn keep(&mut self, world: &World, remotes: &[Remote]) {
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
        self.frames.push_back(Frame { world: world.clone(), remotes: remotes.to_vec() });
    }

    /// Everything as it was at this step, somewhere between two frames.
    fn picture(&self, tick: f32) -> Option<Frame> {
        let after = self.frames.iter().position(|f| f.world.tick as f32 > tick).unwrap_or(self.frames.len() - 1);
        let (a, b) = (self.frames.get(after.saturating_sub(1))?, self.frames.get(after)?);
        let apart = b.world.tick.saturating_sub(a.world.tick).max(1) as f32;
        Some(blend(a, b, ((tick - a.world.tick as f32) / apart).clamp(0.0, 1.0)))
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

fn blend(a: &Frame, b: &Frame, t: f32) -> Frame {
    let mix = |a: f32, b: f32| a + (b - a) * t;
    let turn = |a: f32, b: f32| a + wrap(b - a) * t;
    let place = |a: &mut sim::Vec3, b: &sim::Vec3| {
        // Whatever was put somewhere else did not fly there.
        if (b.s - a.s).abs() < 8.0 {
            *a = sim::Vec3 { x: mix(a.x, b.x), y: mix(a.y, b.y), s: mix(a.s, b.s) };
        }
    };
    let walk = |a: &mut Option<sim::Walker>, b: &Option<sim::Walker>| {
        if let (Some(a), Some(b)) = (a, b) {
            (a.x, a.y, a.s, a.yaw) = (mix(a.x, b.x), mix(a.y, b.y), mix(a.s, b.s), turn(a.yaw, b.yaw));
        }
    };
    let body = |a: &mut Body, b: &Body| {
        if (b.s - a.s).abs() < 8.0 {
            (a.x, a.y, a.s, a.yaw) = (mix(a.x, b.x), mix(a.y, b.y), mix(a.s, b.s), turn(a.yaw, b.yaw));
        }
    };
    let (mut w, next) = (a.world.clone(), &b.world);
    w.time = mix(w.time, next.time);
    if (next.car.s - w.car.s).abs() < 8.0 && w.foot.is_none() == next.foot.is_none() {
        (w.car.x, w.car.s) = (mix(w.car.x, next.car.x), mix(w.car.s, next.car.s));
        (w.car.yaw, w.car.drift) = (turn(w.car.yaw, next.car.yaw), turn(w.car.drift, next.car.drift));
    }
    walk(&mut w.foot, &next.foot);
    place(&mut w.ball.pos, &next.ball.pos);
    for (a, b) in w.guests.iter_mut().zip(&next.guests) {
        place(&mut a.ball.pos, &b.ball.pos);
    }
    for (a, b) in w.loose.iter_mut().zip(&next.loose).filter(|(a, b)| a.vehicle == b.vehicle) {
        body(&mut a.body, &b.body);
        a.roll = mix(a.roll, b.roll);
    }
    let mut remotes = a.remotes.clone();
    for (a, b) in remotes.iter_mut().zip(&b.remotes).filter(|(a, b)| a.id == b.id) {
        place(&mut a.car, &b.car);
        (a.yaw, a.drift) = (turn(a.yaw, b.yaw), turn(a.drift, b.drift));
        walk(&mut a.foot, &b.foot);
    }
    Frame { world: w, remotes }
}

/// Swaps the film in for the real world, and says where to look from.
pub fn show(mut game: ResMut<Game>, mut session: ResMut<Session>, settings: Res<Settings>) {
    let game = &mut *game;
    let film = &mut game.film;
    (film.shot, film.struck) = (None, false);
    if game.backdrop || game.world.phase != Phase::Playing {
        return;
    }
    film.keep(&game.world, &session.remotes);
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
    if film.stand.as_ref().is_none_or(|(crash, _)| *crash != since) {
        film.stand = Some((since, Stand::choose(&film.frames, since)));
    }
    let calm = settings.effects.strength() < 1.0;
    film.shot = film.stand.as_ref().map(|(_, stand)| stand.shot(&picture.world, calm));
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

/// Where somebody at the side of the road would have filmed it from.
struct Stand {
    eye: Vec3,
    /// Where it happened, and where the driver ended up.
    ends: [Vec3; 2],
}

impl Stand {
    fn choose(frames: &VecDeque<Frame>, since: u32) -> Self {
        let near = |f: &&Frame| f.world.tick >= since;
        let crash = frames.iter().find(near).unwrap_or(&frames[0]);
        let last = &frames[frames.len() - 1].world;
        let road = last.road;
        let from = victim(&crash.world);
        let to = victim(last);
        let way = if (to.s - from.s).abs() < 3.0 { crash.world.car.yaw.cos().signum() } else { (to.s - from.s).signum() };
        let s = if way > 0.0 { from.s.max(to.s) } else { from.s.min(to.s) } + way * 7.0;
        let side: f32 = if to.x > 0.0 { -1.0 } else { 1.0 };
        // Over the traffic if somebody would drive through the picture.
        let spots = [(side, 2.6), (-side, 2.6), (side, 5.0), (-side, 5.0)].map(|(side, y): (f32, f32)| {
            let y = road.ceiling(s).map_or(y, |top| y.min(top - 0.7));
            sim::Vec3 { x: road.keep_in(side * (HALF_ROAD - 0.7), s, 0.7), y, s }
        });
        let hidden = |eye: &sim::Vec3| {
            let around = frames.iter().filter(near).step_by(6);
            around.filter(|f| is_hidden(&f.world, eye, &victim(&f.world))).count()
        };
        let eye = spots.iter().min_by_key(|eye| hidden(eye)).unwrap_or(&spots[0]);
        let place = |p: &sim::Vec3| at(road, p.x, p.y, p.s);
        Self { eye: place(eye), ends: [place(&from), place(&to)] }
    }

    fn shot(&self, w: &World, calm: bool) -> Shot {
        let eye = self.eye;
        if calm {
            // Stands still, and has all of it in one picture.
            let ways = self.ends.map(|end| (end - eye).normalize_or(Vec3::NEG_Z));
            // It is measured from top to bottom, and most of this goes across.
            let wide = ways[0].angle_between(ways[1]).to_degrees() * 0.56 + 19.0;
            return (eye, eye + (ways[0] + ways[1]) * 10.0 + Vec3::Y, wide.min(75.0));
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
    foot.unwrap_or(sim::Vec3 { x: w.car.x, y: 0.8, s: w.car.s })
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

    /// The film stands in for the real world, which must go on as if there were none.
    #[test]
    fn a_replay_leaves_the_real_world_alone() {
        let mut app = App::new();
        app.insert_resource(Game::new(default(), default(), false))
            .init_resource::<Session>()
            .init_resource::<Settings>()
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
