//! The world moves in steps of 1/240 s, but screens don't show pictures at those moments. So
//! what is drawn lies between the last two steps, where the clock really is. It takes the place
//! of the real thing only while a picture is drawn, as the film of a crash does.

use bevy::prelude::*;
use sim::{Body, Vec3 as Spot, Walker, World, wrap};

use crate::Game;

/// Whatever got further than this in one step was put there, in meters.
const JUMP: f32 = 2.0;

/// Where everything is that moves.
#[derive(Clone, Debug, Default, PartialEq)]
struct Pose {
    tick: u32,
    time: f32,
    /// On the endless road everything is put back by a lap now and then.
    laps: i64,
    /// x, s, yaw, drift, steered, and how far down a hole.
    car: [f32; 6],
    /// How it is tilted, and whether it is a bike in the air.
    tilt: Option<(f32, f32)>,
    flies: bool,
    pull: (f32, f32),
    foot: Option<[f32; 4]>,
    ball: [f32; 3],
    guests: Vec<(u8, [f32; 3])>,
    /// Vehicle, x, y, s, yaw and roll.
    loose: Vec<(u32, [f32; 5])>,
}

fn spot(p: &Spot) -> [f32; 3] {
    [p.x, p.y, p.s]
}

fn stand(f: &Walker) -> [f32; 4] {
    [f.x, f.y, f.s, f.yaw]
}

fn body(b: &Body, roll: f32) -> [f32; 5] {
    [b.x, b.y, b.s, b.yaw, roll]
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn turn(a: f32, b: f32, t: f32) -> f32 {
    a + wrap(b - a) * t
}

impl Pose {
    /// Into the same memory every time.
    fn take(&mut self, w: &World) {
        (self.tick, self.time) = (w.tick, w.time);
        self.laps = w.cut.map_or(0, |run| i64::from(run.laps));
        let c = &w.car;
        self.car = [c.x, c.s, c.yaw, c.drift, c.steered, c.fall.y];
        self.pull = c.pull;
        let b = c.balance();
        self.flies = b.flying;
        self.tilt = c.tumble.map(|t| (t.tilt.roll, t.tilt.pitch)).or(c.kind.is_bike().then_some((b.lean, b.pitch)));
        self.foot = w.foot.as_ref().map(stand);
        self.ball = spot(&w.ball.pos);
        self.guests.clear();
        self.guests.extend(w.guests.iter().map(|g| (g.id, spot(&g.ball.pos))));
        self.loose.clear();
        self.loose.extend(w.loose.iter().map(|l| (l.vehicle, body(&l.body, l.roll))));
    }

    fn put(&self, w: &mut World) {
        w.time = self.time;
        let c = &mut w.car;
        [c.x, c.s, c.yaw, c.drift, c.steered, c.fall.y] = self.car;
        c.pull = self.pull;
        if let Some((roll, pitch)) = self.tilt {
            c.balance_at(roll, pitch);
            c.tumble.iter_mut().for_each(|t| (t.tilt.roll, t.tilt.pitch) = (roll, pitch));
        }
        if let (Some(f), Some(at)) = (&mut w.foot, self.foot) {
            [f.x, f.y, f.s, f.yaw] = at;
        }
        [w.ball.pos.x, w.ball.pos.y, w.ball.pos.s] = self.ball;
        for (g, (_, at)) in w.guests.iter_mut().zip(&self.guests) {
            [g.ball.pos.x, g.ball.pos.y, g.ball.pos.s] = *at;
        }
        for (l, (_, at)) in w.loose.iter_mut().zip(&self.loose) {
            [l.body.x, l.body.y, l.body.s, l.body.yaw, l.roll] = *at;
        }
    }

    /// Moves this back towards where everything was a step before.
    fn blend(&mut self, before: &Pose, t: f32) {
        self.time = mix(before.time, self.time, t);
        let back = (before.laps - self.laps) as f32 * sim::cutup::LAP;
        // So far apart only two numbers for the same place are, on the dirt track.
        let same = |x: f32, s: f32, to: f32| if (to - s).abs() > sim::dirt::SHORT / 2.0 { sim::Road::DivotDowns.near(x, s, to) } else { (x, s) };
        let mut a = before.car;
        a[1] += back;
        (a[0], a[1]) = same(a[0], a[1], self.car[1]);
        // On the ground a bike turns around a tire, and in the air around itself, so there is nothing between the two.
        let leaps = self.flies != before.flies;
        if let (Some(a), Some(b)) = (before.tilt, self.tilt)
            && !leaps
        {
            self.tilt = Some(crate::tumbling::mix(a, b, t));
        }
        let b = &mut self.car;
        if (b[0] - a[0]).hypot(b[1] - a[1]) < JUMP {
            *b = [mix(a[0], b[0], t), mix(a[1], b[1], t), turn(a[2], b[2], t), turn(a[3], b[3], t), mix(a[4], b[4], t), if leaps { b[5] } else { mix(a[5], b[5], t) }];
            self.pull = (mix(before.pull.0, self.pull.0, t), mix(before.pull.1, self.pull.1, t));
        }
        let foot = before.foot.map(|[x, y, s, yaw]| {
            let (x, s) = same(x, s, self.foot.map_or(s, |f| f[2]));
            [x, y, s, yaw]
        });
        if let (Some(a), Some(b)) = (&foot, &mut self.foot)
            && (b[0] - a[0]).hypot(b[2] - a[2]) < JUMP
        {
            *b = [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t), turn(a[3], b[3], t)];
        }
        let fly = |a: &[f32; 3], b: &mut [f32; 3]| {
            if (b[0] - a[0]).hypot(b[2] - a[2]) < JUMP {
                *b = [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)];
            }
        };
        fly(&before.ball, &mut self.ball);
        for (a, b) in before.guests.iter().zip(&mut self.guests).filter(|(a, b)| a.0 == b.0) {
            fly(&a.1, &mut b.1);
        }
        for ((_, a), (_, b)) in before.loose.iter().zip(&mut self.loose).filter(|(a, b)| a.0 == b.0) {
            let mut a = *a;
            a[2] += back;
            if (b[0] - a[0]).hypot(b[2] - a[2]) < JUMP {
                *b = [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t), turn(a[3], b[3], t), turn(a[4], b[4], t)];
            }
        }
    }
}

#[derive(Default)]
pub struct Glide {
    /// Everything one step ago.
    before: Pose,
    /// As it really is, and as it is drawn, while a picture is made.
    real: Pose,
    drawn: Pose,
    shown: bool,
    /// How far the clock is from that step to the next, 0..1.
    pub part: f32,
}

impl Glide {
    /// Call before the last step of a frame.
    pub fn mark(&mut self, w: &World) {
        self.before.take(w);
    }

    fn show(&mut self, w: &mut World) {
        self.shown = false;
        // Another round has begun, or nothing has moved yet.
        // A match stands still at its end while our own car rolls on.
        if w.tick.wrapping_sub(self.before.tick) > 1 || self.part >= 1.0 {
            return;
        }
        self.real.take(w);
        self.drawn.clone_from(&self.real);
        self.drawn.blend(&self.before, self.part.max(0.0));
        self.drawn.put(w);
        self.shown = true;
    }

    fn put_back(&mut self, w: &mut World) {
        if !std::mem::take(&mut self.shown) {
            return;
        }
        // Somebody may have put things elsewhere since, or begun another round.
        let real = std::mem::take(&mut self.real);
        self.real.take(w);
        if self.real == self.drawn {
            real.put(w);
        }
        self.real = real;
    }
}

/// After the film, which draws something else altogether.
pub fn show(mut game: ResMut<Game>) {
    let game = &mut *game;
    if !game.film.is_rolling() {
        game.glide.show(&mut game.world);
    }
}

/// Back to the real world, before anything else happens in it.
pub fn put_back(mut game: ResMut<Game>) {
    let game = &mut *game.bypass_change_detection();
    game.glide.put_back(&mut game.world);
}
