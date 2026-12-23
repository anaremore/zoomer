//! Bales of straw that are knocked about. The rules only know which stacks are gone and what that costs. Where the
//! bales fly and come to rest is for the eyes, so everybody may see that a little differently.

use bevy::prelude::*;
use sim::downhill::{BALE, BALES};

use super::{CREAM, ORANGE, ROAD, ground::bale, v};
use crate::{
    art::Shape,
    epic::puffs::Puffs,
    net::Remote,
    track::{at, lying},
};

/// Two side by side and one on top.
pub const PIECES: usize = 3;
pub const TOP: usize = 2;
const LOW: Vec3 = Vec3::new(BALE - 0.04, 0.8, 1.1);
const HIGH: Vec3 = Vec3::new(BALE + 0.1, 0.62, 0.95);
/// They stay between the barriers.
const EDGE: f32 = sim::HALF_ROAD - 0.7;
/// What dragging over the road takes, m/s^2.
const DRAGS: f32 = 7.0;
/// Seconds after a hit before the same bale can be hit again, so that it isn't kicked along by every frame.
const AGAIN: f32 = 0.2;

/// Across the road, up, and back up the hill, like the world of somebody who looks down it.
#[derive(Clone, Copy)]
pub struct Bit {
    size: Vec3,
    pos: Vec3,
    vel: Vec3,
    turn: Quat,
    spin: Vec3,
    awake: bool,
    hit: f32,
}

#[derive(Resource)]
pub struct Straw(pub [[Bit; PIECES]; BALES.len()]);

impl Default for Straw {
    fn default() -> Self {
        Self(std::array::from_fn(|i| std::array::from_fn(|k| Bit::standing(i, k))))
    }
}

/// A bale around its middle. The one on top has a tee in it, so that it can be seen from afar.
pub fn one(top: bool) -> Shape {
    let mut m = Shape::new();
    let size = if top { HIGH } else { LOW };
    bale(&mut m, v(0.0, -size.y / 2.0, 0.0), (size.x, size.y, size.z));
    if top {
        m.rod(v(0.0, 0.31, 0.0), v(0.0, 1.19, 0.0), 0.05, 5, CREAM);
        for back in [false, true] {
            let (a, b, c) = (v(0.0, 1.19, 0.0), v(0.0, 0.69, 0.0), v(0.75, 0.94, 0.0));
            if back { m.tri(a, c, b, ORANGE) } else { m.tri(a, b, c, ORANGE) };
        }
    }
    m
}

/// What knocks them about: where it is, how fast, which way it points, and how wide, long and high it is.
struct Bumper {
    pos: Vec3,
    vel: Vec3,
    /// Forward and to the right.
    ahead: Vec3,
    right: Vec3,
    half: (f32, f32),
    high: f32,
}

impl Bumper {
    fn new((x, y, s): (f32, f32, f32), (vx, vs): (f32, f32), heading: f32, kind: sim::CarKind) -> Self {
        let spec = kind.spec();
        let (sin, cos) = heading.sin_cos();
        Self {
            pos: v(x, y, -s),
            vel: v(vx, 0.0, -vs),
            ahead: v(sin, 0.0, -cos),
            right: v(cos, 0.0, sin),
            half: (spec.half_width, spec.half_length),
            high: if spec.mass > 5.0 { 2.8 } else { 1.3 },
        }
    }
}

impl Bit {
    pub fn standing(i: usize, k: usize) -> Self {
        let (x, s) = BALES[i];
        let (size, x, y) = match k {
            TOP => (HIGH, x, LOW.y + HIGH.y / 2.0),
            _ => (LOW, x + (k as f32 - 0.5) * BALE, LOW.y / 2.0),
        };
        Self { size, pos: v(x, y, -s), vel: Vec3::ZERO, turn: Quat::IDENTITY, spin: Vec3::ZERO, awake: false, hit: 0.0 }
    }

    pub fn place(&self) -> Transform {
        let s = -self.pos.z;
        Transform::from_translation(at(ROAD, self.pos.x, self.pos.y, s)).with_rotation(lying(ROAD, s, 0.0) * self.turn)
    }

    /// How far its lowest corner is below its middle.
    fn reach(&self) -> f32 {
        let up = self.turn.inverse() * Vec3::Y;
        up.abs().dot(self.size / 2.0)
    }

    fn meets(&self, b: &Bumper) -> bool {
        let off = self.pos - b.pos;
        off.dot(b.ahead).abs() < b.half.1 + 0.5 && off.dot(b.right).abs() < b.half.0 + 0.65 && (-self.reach()..b.high + self.reach()).contains(&off.y)
    }

    /// Away from what hit it: ahead, and to the side it was on. What lies on top is left behind and goes over the roof.
    fn struck(&mut self, b: &Bumper, top: bool, share: f32, air: &mut Puffs) {
        let closing = (b.vel - self.vel).dot(b.ahead);
        if closing < 1.0 {
            return;
        }
        let off = (self.pos - b.pos).dot(b.right);
        let side = if off.abs() > 0.3 { off.signum() } else if air.chance() < 0.5 { -1.0 } else { 1.0 };
        let (ahead, up) = if top { (0.45 + 0.2 * air.chance(), 3.2 + 0.07 * closing) } else { (0.85 + 0.25 * air.chance(), 1.2 + 0.05 * closing) };
        let hard = closing * share;
        self.vel += b.ahead * hard * ahead + b.right * side * hard * (0.10 + 0.14 * air.chance()) + Vec3::Y * up * share;
        let wild = v(-0.5 - air.chance(), 1.6 * (air.chance() - 0.5), -side * air.chance());
        self.spin = wild * (hard * 0.35).min(9.0);
        (self.awake, self.hit) = (true, AGAIN);
    }

    fn step(&mut self, dt: f32) {
        self.hit = (self.hit - dt).max(0.0);
        self.vel.y -= 9.81 * dt;
        self.pos += self.vel * dt;
        self.turn = (Quat::from_scaled_axis(self.spin * dt) * self.turn).normalize();
        if self.pos.x.abs() > EDGE {
            self.pos.x = self.pos.x.clamp(-EDGE, EDGE);
            self.vel.x *= -0.35;
        }
        let ground = ROAD.floor(self.pos.x, -self.pos.z) + self.reach();
        if self.pos.y > ground {
            return;
        }
        self.pos.y = ground;
        self.vel.y = if self.vel.y < -1.5 { self.vel.y * -0.32 } else { 0.0 };
        let flat = v(self.vel.x, 0.0, self.vel.z);
        let pace = flat.length();
        let slower = flat * (1.0 - (DRAGS * dt / pace.max(0.01)).min(1.0));
        (self.vel.x, self.vel.z) = (slower.x, slower.z);
        // It tumbles over its corners while it is fast, and then drops onto the side that is nearest.
        let rolls = v(flat.z, 0.0, -flat.x) * 1.1;
        self.spin += (rolls.clamp_length_max(9.0) - self.spin) * (6.0 * dt).min(1.0);
        if pace < 3.5 {
            let near = [Vec3::X, Vec3::Y, Vec3::Z].map(|a| self.turn * a).into_iter().max_by(|a, b| a.y.abs().total_cmp(&b.y.abs())).unwrap_or(Vec3::Y);
            let home = Quat::from_rotation_arc(near * near.y.signum(), Vec3::Y);
            self.turn = (Quat::IDENTITY.slerp(home, (9.0 * dt).min(1.0)) * self.turn).normalize();
            self.spin *= 1.0 - (9.0 * dt).min(1.0);
            if pace < 0.05 && near.y.abs() > 0.9999 {
                self.awake = false;
            }
        }
    }
}

impl Straw {
    pub fn step(&mut self, w: &sim::World, others: &[Remote], air: &mut Puffs, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let me = &w.car;
        let own = Bumper::new((me.x, me.fall.y, me.s), (me.velocity_x(), me.velocity_s()), me.heading(), me.kind);
        let theirs = others.iter().filter(|r| r.foot.is_none()).map(|r| Bumper::new((r.car.x, r.car.y, r.car.s), r.velocity, r.yaw + r.drift, r.kind));
        let all: Vec<Bumper> = std::iter::once(own).chain(theirs).collect();
        for stack in &mut self.0 {
            for b in &all {
                if stack.iter().all(|bit| (bit.pos.z - b.pos.z).abs() > 12.0) {
                    continue;
                }
                let stands = stack.iter().all(|bit| !bit.awake && bit.hit == 0.0 && bit.vel == Vec3::ZERO);
                let met: [bool; PIECES] = std::array::from_fn(|k| stack[k].hit == 0.0 && stack[k].meets(b));
                for (k, bit) in stack.iter_mut().enumerate() {
                    if met[k] {
                        bit.struck(b, k == TOP, 1.0, air);
                    } else if stands && met.contains(&true) {
                        // The rest of a stack that is clipped comes down too.
                        bit.struck(b, k == TOP, 0.3, air);
                    }
                }
            }
            stack.iter_mut().filter(|bit| bit.awake).for_each(|bit| bit.step(dt));
        }
    }
}
