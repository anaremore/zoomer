//! People who fly through the air. The rules say where players are, and everything else here is only for
//! show: how they hit trucks, slide off a hood and end up on the road. `doll.rs` moves them, and this
//! knows what there is to run into. `foot.rs` throws them and draws them.
//!
//! Nothing of it is sent, so others see much the same, but not exactly. It costs nothing while nobody flies.

mod doll;
#[cfg(test)]
mod tests;

use std::f32::consts::PI;

use bevy::prelude::*;
use sim::{Act, Body, CarKind, Kind, Life, Road, Walker, World, over_hole, putt};

pub use doll::{Block, Doll, Tie};

use crate::{
    foot::Key,
    palace,
    people::{rig::{ANKLE, Frame, Joint, Pose}, rise},
    track::{at, lying},
};

/// So many at once. Whoever comes later only turns over, as in the simplest of games.
pub const MOST: usize = 6;
/// Blocks near one of them.
const NEAR: usize = 12;
/// Seconds between two looks at who is around, and how far those reach.
const LOOKS: f32 = 0.12;
const AROUND: f32 = 40.0;
/// How far the hips are over where the rules have somebody who flies.
const OVER: f32 = 0.3;
/// How long it takes to get up. The rules let them walk a little sooner, and then they do so half bent.
const RISES: f32 = 1.2;

pub struct Fall {
    pub key: Key,
    pub doll: Doll,
    /// Seconds since they began to get up.
    pub up: Option<f32>,
    /// How long they had been flying at the last look, by the rules.
    pub since: f32,
    /// Seconds since something was last heard of it, and how often that was.
    pub heard: (f32, u32),
}

#[derive(Resource)]
pub struct Falls {
    pub all: Vec<Fall>,
    around: Vec<u32>,
    looked: f32,
    /// When it was in the world at the last look.
    pub time: f32,
}

impl Default for Falls {
    fn default() -> Self {
        Self { all: Vec::with_capacity(MOST), around: Vec::with_capacity(64), looked: f32::MIN, time: 0.0 }
    }
}

impl Falls {
    pub fn of(&mut self, key: Key) -> Option<&mut Fall> {
        self.all.iter_mut().find(|f| f.key == key)
    }

    pub fn begin(&mut self, key: Key, doll: Doll, since: f32) -> bool {
        self.all.retain(|f| f.key != key);
        let room = self.all.len() < MOST;
        if room {
            self.all.push(Fall { key, doll, up: None, since, heard: (9.0, 0) });
            self.looked = f32::MIN;
        }
        room
    }

    /// Moves one of them on. `gravity` is what pulls them down.
    pub fn go(&mut self, key: Key, w: &World, dt: f32, tie: Option<Tie>, gravity: f32) {
        if self.of(key).is_none() {
            return;
        }
        // Somewhere between two looks nobody comes from further away than that.
        if (w.time - self.looked).abs() > LOOKS {
            self.looked = w.time;
            let Self { all, around, .. } = self;
            around.clear();
            around.extend((0..w.traffic.vehicles.len()).filter(|&i| {
                w.shown(i).is_some_and(|b| all.iter().any(|f| (b.s - f.doll.from + f.doll.hips().z).abs() < AROUND + b.half_length))
            }).map(|i| i as u32));
        }
        let Self { all, around, .. } = self;
        let Some(it) = all.iter_mut().find(|f| f.key == key) else { return };
        it.heard.0 += dt;
        if let Some(up) = &mut it.up {
            *up += dt;
            return;
        }
        let mut blocks = Blocks { all: [Block::default(); NEAR], count: 0, from: it.doll.from, hips: it.doll.hips() };
        sim::meet::solids(w.road).for_each(|b| blocks.stands(&b));
        around.iter().for_each(|&i| blocks.vehicle(w, i));
        w.driven.iter().for_each(|d| blocks.add(d.vehicle, w.traffic.vehicles.get(d.vehicle as usize).map_or(Kind::Car, |v| v.kind), &d.body, 0.0));
        if w.foot.is_none() {
            blocks.add(w.ride, Kind::Own(w.car.kind), &w.car.body(), 0.0);
        }
        it.doll.go(dt, &Course { w, from: it.doll.from }, &blocks.all[..blocks.count], tie, gravity);
        if tie.is_none() && !it.doll.asleep {
            // The rules keep the others out of what moves on the course.
            let (hips, vel) = (it.doll.hips(), it.doll.velocity());
            let was = Walker { y: hips.y, vx: vel.x, vy: vel.y, vs: -vel.z, ..Walker::at(hips.x, it.doll.from - hips.z, 0.0) };
            let mut now = was;
            (0..4).for_each(|_| w.keep_clear(&mut now));
            if (now.x, now.s) != (was.x, was.s) {
                it.doll.shift(Vec3::new(now.x - was.x, 0.0, was.s - now.s));
                it.doll.knock(Vec3::new(now.vx, now.vy, -now.vs));
            }
        }
    }

    /// Where somebody really ended up who won't get up again. The rules only know about where that is, and nothing
    /// depends on it: see `foot::tumble`.
    pub fn lies(&self, key: Key, w: &Walker, life: Life) -> Option<Walker> {
        let it = self.all.iter().find(|f| f.key == key && f.up.is_none()).filter(|_| matches!(life, Life::Dying(_)) && matches!(w.act, Act::Tumbling(_)))?;
        let (hips, vel) = (it.doll.hips(), it.doll.velocity());
        Some(Walker { x: hips.x, y: hips.y - OVER, s: it.doll.from - hips.z, vx: vel.x, vy: vel.y, vs: -vel.z, ..*w })
    }

    /// How somebody is drawn who flies or lies there.
    pub fn drawn(&self, key: Key, road: Road) -> Option<(Pose, Transform)> {
        let it = self.all.iter().find(|f| f.key == key)?;
        let (pose, place) = it.doll.pose();
        let hips = it.doll.hips();
        let place = Transform::from_xyz(-hips.x, 0.0, -hips.z) * place;
        Some((pose, stands(road, hips.x, it.doll.from - hips.z) * place))
    }

    /// The same for somebody who gets up to where the rules have them, on `ground`, and to what they do there.
    pub fn rises(&self, key: Key, road: Road, frame: &Frame, ground: Transform, want: &Pose, walks: bool) -> Option<(Pose, Transform)> {
        let it = self.all.iter().find(|f| f.key == key)?;
        let t = it.up?;
        let (mut lay, there) = self.drawn(key, road)?;
        let soft = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let (u, (yaw, on_back)) = (t / RISES, it.doll.faces());
        let (stand, first) = (Vec3::Y * (frame.thigh + frame.shin + ANKLE), rise::lies(frame, on_back));
        let (s, hips) = (it.doll.from - it.doll.hips().z, there.transform_point(stand));
        // The way they lie first. They turn round with small steps once they are half up.
        let turned = lying(road, s, yaw);
        let from = Transform::from_translation(hips - turned * first).with_rotation(turned);
        let (turns, far) = (soft((u - 0.5) / 0.5), from.rotation.angle_between(ground.rotation));
        let steps = (turns * PI * 2.0 * (far / 1.6).ceil()).sin() * 0.13 * (far / 1.6).min(1.0);
        let here = Transform {
            translation: from.translation.lerp(ground.translation, soft((u - 0.1) / 0.75)),
            rotation: from.rotation.slerp(ground.rotation, turns),
            scale: Vec3::ONE,
        };
        let back = here.rotation.inverse();
        lay.hips = back * (hips - here.translation) - stand;
        lay.turn(Joint::Hips, back * there.rotation * lay.joints[Joint::Hips as usize]);
        let own = soft((u - 0.72) / 0.28).max(if walks { soft((t - sim::RISE_SECONDS) / 0.2) } else { 0.0 });
        Some((lay.blend(&rise::rise(frame, on_back, u, [steps.max(0.0), (-steps).max(0.0)]), soft(t / 0.3)).blend(want, own), here))
    }

    /// Those who are on their feet again are done with it.
    pub fn tidy(&mut self, stays: impl Fn(&Fall) -> bool) {
        self.all.retain(|f| f.up.is_none_or(|t| t < RISES) && stays(f));
    }
}

/// From what is around a place on the road to the world, along the slope that is there.
fn stands(road: Road, x: f32, s: f32) -> Transform {
    Transform::from_translation(at(road, x, 0.0, s)).with_rotation(lying(road, s, 0.0))
}

/// Somebody who flies off from where the `place` in the world is, at so many m/s across, up and along.
pub fn throw(road: Road, frame: Frame, pose: &Pose, place: Transform, (x, s): (f32, f32), vel: Vec3, seed: u32, wild: f32) -> Doll {
    let near = Transform::from_matrix(stands(road, x, s).to_matrix().inverse() * place.to_matrix());
    let here = Transform::from_xyz(x, 0.0, 0.0) * near;
    Doll::new(frame, pose, here, s, Vec3::new(vel.x, vel.y, -vel.z), seed, wild)
}

/// Where the rules have a player who flies, as their doll sees it.
pub fn tie(doll: &Doll, w: &Walker) -> Tie {
    Tie { at: Vec3::new(w.x, w.y + OVER, doll.from - w.s), vel: Vec3::new(w.vx, w.vy, -w.vs) }
}

struct Blocks {
    all: [Block; NEAR],
    count: usize,
    from: f32,
    hips: Vec3,
}

/// Where the cabin of a car begins and ends, as shares of its half length from the front, how high the
/// hood is as a share of all of it, and the back behind the cabin. None for what is a box all over.
fn cabin(kind: CarKind) -> Option<(f32, f32, f32)> {
    match kind {
        CarKind::Bus | CarKind::IceCream | CarKind::Truck | CarKind::Van | CarKind::GolfCart => None,
        CarKind::Pickup => Some((0.42, -0.2, 0.6)),
        CarKind::Woodie => Some((0.35, -0.95, 0.6)),
        kind if kind.is_bike() => None,
        _ => Some((0.3, -0.68, 0.64)),
    }
}

impl Blocks {
    fn vehicle(&mut self, w: &World, i: u32) {
        let Some(b) = w.shown(i as usize) else { return };
        self.add(i, w.traffic.vehicles[i as usize].kind, &b, w.loose_at(i as usize).map_or(0.0, |l| l.roll));
    }

    fn add(&mut self, vehicle: u32, kind: Kind, b: &Body, roll: f32) {
        let at = Vec2::new(b.x, self.from - b.s);
        let vel = Vec2::new(b.vx, -b.vs);
        // As far as both get within one long frame.
        let reach = b.half_length + 3.0 + vel.length() * 0.05;
        if self.count >= NEAR || at.distance_squared(self.hips.xz()) > reach * reach {
            return;
        }
        let tall = kind.size().1;
        let (sin, cos) = (roll.sin().abs(), roll.cos().abs());
        // On its side it is as high as it was wide.
        let (wide, high) = (b.half_width * cos + tall / 2.0 * sin, tall * cos + 2.0 * b.half_width * sin);
        let whole = Block { vehicle, at, yaw: b.yaw, vel, spin: b.spin, half: Vec2::new(wide, b.half_length), low: b.y, top: b.y + high };
        let Some((front, back, hood)) = cabin(kind.car()).filter(|_| sin < 0.4 && !matches!(kind, Kind::Dumper)) else {
            return self.push(whole);
        };
        self.push(Block { top: b.y + high * hood, ..whole });
        let middle = (front + back) / 2.0 * b.half_length;
        let ahead = Vec2::new(b.yaw.sin(), -b.yaw.cos()) * middle;
        // It goes round with the rest, and not about its own middle.
        let round = Vec2::new(-ahead.y, ahead.x) * b.spin;
        self.push(Block { at: at + ahead, vel: vel + round, half: Vec2::new(wide * 0.84, (front - back) / 2.0 * b.half_length), ..whole });
    }

    /// A shop, a lamp or a parked car at a meet. The rules stop people there as well.
    fn stands(&mut self, b: &sim::meet::Solid) {
        let (at, half) = (Vec2::new(b.x, self.from - b.s), Vec2::new(b.half_width, b.half_length));
        if ((self.hips.xz() - at).abs() - half).max(Vec2::ZERO).length() < 4.0 {
            self.push(Block { vehicle: u32::MAX, at, half, top: b.high, ..Block::default() });
        }
    }

    fn push(&mut self, b: Block) {
        if self.count < NEAR {
            self.all[self.count] = b;
            self.count += 1;
        }
    }
}

/// The road and all that stands beside it.
struct Course<'a> {
    w: &'a World,
    from: f32,
}

impl doll::Place for Course<'_> {
    fn floor(&self, p: Vec3) -> (f32, Vec3) {
        let (x, s, road) = (p.x, self.from - p.z, self.w.road);
        if road == Road::PuttPalace {
            let hole = putt::hole_at(s);
            let (across, along) = if hole.inside(x, s) { hole.slope(x, s) } else { (0.0, 0.0) };
            return (palace::floor(x, s), Vec3::new(-across, 1.0, along).normalize());
        }
        if self.w.traffic.hole && over_hole(x, s) {
            return (-sim::HOLE_DEPTH, Vec3::Y);
        }
        if !road.hilly() {
            return (0.0, Vec3::Y);
        }
        let (across, along) = road.slope(x, s);
        (road.floor(x, s), Vec3::new(-across, 1.0, along).normalize())
    }

    fn walls(&self, p: &mut Vec3, radius: f32) -> Option<Vec3> {
        let (s, road) = (self.from - p.z, self.w.road);
        if road == Road::PuttPalace {
            let hole = putt::hole_at(s);
            for wall in &hole.walls {
                let (a, b) = (Vec2::new(wall.a.0, wall.a.1), Vec2::new(wall.b.0, wall.b.1));
                let (here, line) = (Vec2::new(p.x, s), b - a);
                let on = a + line * ((here - a).dot(line) / line.length_squared()).clamp(0.0, 1.0);
                let (away, room) = (here - on, putt::WALL_HALF + radius);
                if away.length_squared() < room * room && p.y - radius * 0.5 < hole.floor(on.x, on.y) + wall.height {
                    let n = away.normalize_or(Vec2::Y);
                    let to = on + n * room;
                    (p.x, p.z) = (to.x, self.from - to.y);
                    return Some(Vec3::new(n.x, 0.0, -n.y));
                }
            }
        }
        if let Some(top) = road.ceiling(s).filter(|top| p.y > top - radius) {
            p.y = top - radius;
            return Some(Vec3::NEG_Y);
        }
        let (on, _) = sim::meet::off_street(road, (s, 0.0), radius);
        if on != s {
            p.z = self.from - on;
            return Some(Vec3::NEG_Z);
        }
        let inside = road.keep_in(p.x, s, radius);
        if inside == p.x {
            return None;
        }
        let n = Vec3::X * (inside - p.x).signum();
        p.x = inside;
        Some(n)
    }
}

/// Whether a vehicle has run into somebody who stands there, and how fast it goes.
pub fn struck(w: &World, p: &Walker) -> Option<(u32, Vec3)> {
    let hit = |b: &Body, height: f32| p.gap(b) < 0.15 && p.y < b.y + height;
    (0..w.traffic.vehicles.len()).find_map(|i| {
        let b = w.shown(i).filter(|b| (b.s - p.s).abs() < 12.0 && hit(b, w.traffic.vehicles[i].kind.size().1))?;
        Some((i as u32, Vec3::new(b.vx, 0.0, b.vs)))
    })
}
