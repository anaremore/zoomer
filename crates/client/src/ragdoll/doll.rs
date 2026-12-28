//! Somebody who has no say in where their arms and legs go: thirteen balls on sticks. Each step moves
//! them, puts the sticks right again a few times, and keeps every ball out of vehicles, walls and the
//! ground. Joints only bend the way they do in people, so it stays funny.
//!
//! `x` is across the road and `y` up from its surface, as everywhere, and `z` against it like in the
//! pictures, counted from a place nearby: far down the road there are not enough digits for small steps.

use bevy::prelude::*;

use crate::people::{
    Dice,
    rig::{ANKLE, Frame, JOINTS, Joint, Pose},
    walk::hang,
};

/// Left before right, and in this order everywhere.
pub const BALLS: usize = 13;
const HEAD: usize = 0;
const SHOULDER: usize = 1;
const ELBOW: usize = 3;
const HAND: usize = 5;
const HIP: usize = 7;
const KNEE: usize = 9;
const FOOT: usize = 11;

/// The longest step, and the shortest that is worth taking.
const STEP: f32 = 1.0 / 240.0;
const LEAST: f32 = 1.0 / 480.0;
/// How often the sticks are put right in each.
const ROUNDS: usize = 4;
/// Nobody flies faster than this, m/s.
const FASTEST: f32 = 60.0;
/// Bounce and grip on the ground, and on bodywork, which is smoother.
const GROUND: (f32, f32) = (0.32, 0.65);
const METAL: (f32, f32) = (0.28, 0.28);
/// What rolling along costs, m/s².
const ROLLS: f32 = 8.0;
/// Slower than this for so long, and they lie still.
const STILL: (f32, f32) = (0.3, 0.3);
/// What they can be away from where they should be without being pulled there, in meters.
const SLACK: f32 = 0.35;
/// The hardest that anything but a hit changes their way in the air, m/s², and how soon it may stop them there, 1/s.
const STEERS: (f32, f32) = (9.0, 2.0);
/// A ledge that is higher than this is a wall.
const LEDGE: f32 = 0.5;

/// Something solid that moves: a box that stands on the road and reaches down to it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Block {
    pub vehicle: u32,
    /// Its middle, at the end of the frame, and how far it is turned to the right.
    pub at: Vec2,
    pub yaw: f32,
    /// The same per second.
    pub vel: Vec2,
    pub spin: f32,
    /// Half width and half length.
    pub half: Vec2,
    pub low: f32,
    pub top: f32,
}

/// A block at one moment.
#[derive(Clone, Copy)]
struct Placed {
    at: Vec2,
    sin: f32,
    cos: f32,
}

impl Block {
    fn before(&self, seconds: f32) -> Placed {
        let (sin, cos) = (self.yaw - self.spin * seconds).sin_cos();
        Placed { at: self.at - self.vel * seconds, sin, cos }
    }

    /// Where the bodywork at this place goes.
    fn speed_at(&self, p: Vec3) -> Vec3 {
        Vec3::new(self.vel.x - self.spin * (p.z - self.at.y), 0.0, self.vel.y + self.spin * (p.x - self.at.x))
    }

    /// Whether this place is in it, or closer to it than `room`.
    pub fn has(&self, p: Vec3, room: f32) -> bool {
        let q = self.before(0.0).to(p);
        q.x.abs() < self.half.x + room && q.z.abs() < self.half.y + room && p.y < self.top + room && p.y > self.low - 1.0
    }

    /// Pushes a ball that went from `a` to `b` back out to the side that it came from. Returns which way that is.
    fn expel(&self, (was, now): (&Placed, &Placed), a: Vec3, b: &mut Vec3, radius: f32) -> Option<Vec3> {
        let (from, mut to) = (was.to(a), now.to(*b));
        let far = Vec3::new(self.half.x + radius, self.top + radius, self.half.y + radius);
        // Over it, or beside it all the way. The usual case.
        if from.y > far.y && to.y > far.y || to.y < self.low - 1.0 || from.x.min(to.x) > far.x || from.x.max(to.x) < -far.x || from.z.min(to.z) > far.z || from.z.max(to.z) < -far.z {
            return None;
        }
        let way = to - from;
        // Into which side, and when. Nothing comes from below.
        let (mut enters, mut leaves, mut side) = (0.0, 1.0, None);
        for axis in 0..3 {
            let (p, v, far) = (from[axis], way[axis], far[axis]);
            let sign = if axis == 1 || p > 0.0 { 1.0 } else { -1.0 };
            if p * sign >= far {
                if v * sign >= 0.0 {
                    return None;
                }
                let t = (far * sign - p) / v;
                if t >= enters {
                    (enters, side) = (t, Some((axis, sign)));
                }
            }
            if v != 0.0 && !(axis == 1 && v < 0.0) {
                leaves = f32::min(leaves, (far * v.signum() - p) / v);
            }
        }
        if side.is_some() && enters > leaves {
            return None;
        }
        // Whoever was in it to begin with takes the shortest way.
        let (axis, sign) = side.unwrap_or_else(|| {
            let deep = [far.x - to.x.abs(), far.y - to.y, far.z - to.z.abs()];
            let axis = (0..3).min_by(|&i, &j| deep[i].total_cmp(&deep[j])).unwrap_or(1);
            (axis, if axis == 1 || to[axis] > 0.0 { 1.0 } else { -1.0 })
        });
        if to[axis] * sign >= far[axis] {
            return None;
        }
        to[axis] = far[axis] * sign + 0.001 * sign;
        *b = now.back(to);
        let mut n = Vec3::ZERO;
        n[axis] = sign;
        Some(now.turned(n))
    }
}

impl Placed {
    /// As seen from the block: to its right, up from the road, and to its back.
    fn to(&self, p: Vec3) -> Vec3 {
        let (x, z) = (p.x - self.at.x, p.z - self.at.y);
        Vec3::new(x * self.cos + z * self.sin, p.y, z * self.cos - x * self.sin)
    }

    fn turned(&self, v: Vec3) -> Vec3 {
        Vec3::new(v.x * self.cos - v.z * self.sin, v.y, v.z * self.cos + v.x * self.sin)
    }

    fn back(&self, p: Vec3) -> Vec3 {
        self.turned(p) + Vec3::new(self.at.x, 0.0, self.at.y)
    }
}

/// What doesn't move, asked for places as the doll has them.
pub trait Place {
    /// How high the ground is, and which way is up from it.
    fn floor(&self, p: Vec3) -> (f32, Vec3);
    /// Keeps a ball of this size out of walls. Returns which way it was pushed.
    fn walls(&self, p: &mut Vec3, radius: f32) -> Option<Vec3>;
}

/// Where the rules have somebody, for whoever must not get far from there.
#[derive(Clone, Copy, Debug)]
pub struct Tie {
    pub at: Vec3,
    pub vel: Vec3,
}

/// Lengths and sizes of one body.
#[derive(Clone, Copy)]
struct Build {
    frame: Frame,
    sticks: [(u8, u8, f32); 12],
    radius: [f32; BALLS],
}

/// How much each ball gives way: the trunk weighs more than hands and feet.
const GIVES: [f32; BALLS] = [0.7, 0.45, 0.45, 1.0, 1.0, 1.6, 1.6, 0.35, 0.35, 0.8, 0.8, 1.3, 1.3];

impl Build {
    fn of(frame: Frame) -> Self {
        let f = &frame;
        let hip = f.waist.0 * 0.5;
        let (tall, neck) = (f.torso - 0.05, 0.05 + 0.17 * f.head);
        let b = |i: usize| i as u8;
        Self {
            sticks: [
                (b(SHOULDER), b(SHOULDER + 1), 2.0 * f.shoulders),
                (b(HIP), b(HIP + 1), 2.0 * hip),
                (b(SHOULDER), b(HIP), tall.hypot(f.shoulders - hip)),
                (b(SHOULDER + 1), b(HIP + 1), tall.hypot(f.shoulders - hip)),
                (b(SHOULDER), b(HIP + 1), tall.hypot(f.shoulders + hip)),
                (b(SHOULDER + 1), b(HIP), tall.hypot(f.shoulders + hip)),
                (b(HEAD), b(SHOULDER), neck.hypot(f.shoulders)),
                (b(HEAD), b(SHOULDER + 1), neck.hypot(f.shoulders)),
                (b(SHOULDER), b(ELBOW), f.arm),
                (b(SHOULDER + 1), b(ELBOW + 1), f.arm),
                (b(HIP), b(KNEE), f.thigh),
                (b(HIP + 1), b(KNEE + 1), f.thigh),
            ],
            radius: {
                let (arm, leg) = (f.arm_radius, f.leg_radius);
                let (chest, waist) = (f.chest.1, f.waist.1);
                [0.145 * f.head, chest, chest, arm, arm, arm + 0.01, arm + 0.01, waist, waist, leg, leg, ANKLE, ANKLE]
            },
            frame,
        }
    }
}

#[derive(Clone)]
pub struct Doll {
    build: Build,
    /// Where on the road `z` begins, in meters along it.
    pub from: f32,
    p: [Vec3; BALLS],
    v: [Vec3; BALLS],
    /// Seconds that have not been worth a step yet.
    left: f32,
    pub age: f32,
    still: f32,
    pub asleep: bool,
    /// They throw their arms about until something stops them, and how much of that there is.
    flails: f32,
    beat: f32,
    /// The vehicle that they came out of, which is in nobody's way until they are.
    pub out_of: Option<u32>,
    /// Seconds since a vehicle last held them up, and since it last sent them flying.
    held: f32,
    kicked: f32,
    /// Seconds since they last touched anything.
    aloft: f32,
    /// The hardest hit of the last frame, m/s.
    pub hit: f32,
    on_ground: bool,
}

struct Touch {
    n: Vec3,
    vel: Vec3,
    of: (f32, f32),
}

fn unit(v: Vec3, or: Vec3) -> Vec3 {
    v.normalize_or(or)
}

impl Doll {
    /// Somebody in this pose and `place`, which flies off at `vel`. `wild` is how much they turn over, 0..1.
    pub fn new(frame: Frame, pose: &Pose, place: Transform, from: f32, vel: Vec3, seed: u32, wild: f32) -> Self {
        let places = pose.places(&frame);
        let joint = |j: Joint| place.transform_point(places[j as usize].translation);
        let head = places[Joint::Head as usize].transform_point(Vec3::Y * 0.17);
        use Joint::*;
        let p = [
            place.transform_point(head),
            joint(ArmL), joint(ArmR), joint(ForearmL), joint(ForearmR), joint(HandL), joint(HandR),
            joint(ThighL), joint(ThighR), joint(ShinL), joint(ShinR), joint(FootL), joint(FootR),
        ];
        let mut dice = Dice(seed | 1);
        let mut some = || (dice.next() >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0;
        // Head over heels the way they go, and a little of everything else.
        let ahead = Vec3::new(vel.x, 0.0, vel.z);
        let over = unit(Vec3::Y.cross(ahead), Vec3::X) * (5.5 + 2.0 * some()) * (ahead.length() / 8.0).min(1.0);
        let turns = (over + Vec3::new(some(), some() * 1.6, some()) * 1.8) * wild;
        let middle = (p[HIP] + p[HIP + 1] + p[SHOULDER] + p[SHOULDER + 1]) / 4.0;
        let v = p.map(|p| vel + turns.cross(p - middle));
        Self { build: Build::of(frame), from, p, v, left: 0.0, age: 0.0, still: 0.0, asleep: false, flails: wild, beat: some() * 3.0, out_of: None, held: 9.0, kicked: 9.0, aloft: 9.0, hit: 0.0, on_ground: false }
    }

    pub fn hips(&self) -> Vec3 {
        (self.p[HIP] + self.p[HIP + 1]) / 2.0
    }

    pub fn velocity(&self) -> Vec3 {
        (self.v[HIP] + self.v[HIP + 1] + self.v[SHOULDER] + self.v[SHOULDER + 1]) / 4.0
    }

    /// Which way they look once they are up, if they get up the shortest way, and whether they lie on their back.
    pub fn faces(&self) -> (f32, bool) {
        let (up, _, front) = self.trunk();
        let on_back = front.y > 0.0;
        let way = front + if on_back { -up } else { up };
        (way.x.atan2(-way.z), on_back)
    }

    pub fn shift(&mut self, by: Vec3) {
        self.p.iter_mut().for_each(|p| *p += by);
    }

    /// Hit by something else than what is around here.
    pub fn knock(&mut self, vel: Vec3) {
        let more = vel - self.velocity();
        self.v.iter_mut().for_each(|v| *v += more);
        self.wake();
    }

    pub fn wake(&mut self) {
        (self.asleep, self.still) = (false, 0.0);
    }

    /// Moves on by `dt` seconds, to where the `blocks` are now.
    pub fn go(&mut self, dt: f32, place: &impl Place, blocks: &[Block], tie: Option<Tie>, gravity: f32) {
        self.hit = 0.0;
        self.age += dt;
        if self.asleep {
            let hips = self.hips();
            let shoved = blocks.iter().any(|b| b.vel.length() > 0.5 && b.has(hips, 0.9));
            if !shoved && tie.is_none_or(|t| flat(t.at - hips).length() < SLACK * 1.8) {
                return;
            }
            self.wake();
        }
        self.left += dt.min(0.05);
        if self.left < LEAST {
            return;
        }
        let steps = (self.left / STEP).ceil().max(1.0);
        let h = self.left / steps;
        self.left = 0.0;
        if let Some(own) = self.out_of {
            let clear = blocks.iter().filter(|b| b.vehicle == own).all(|b| !self.p.iter().zip(self.build.radius).any(|(p, r)| b.has(*p, r)));
            self.out_of = (!clear && self.age < 1.5).then_some(own);
        }
        for i in 1..=steps as u32 {
            self.step(h, (steps - i as f32) * h, place, blocks, tie, gravity);
        }
        // A hand that is stuck somewhere may twitch for ever, so the trunk has more to say.
        let rests = (0..BALLS).all(|i| self.v[i].length() < STILL.0 * if i < ELBOW || i == HIP || i == HIP + 1 { 1.0 } else { 4.0 });
        self.still = if rests && self.on_ground { self.still + dt } else { (self.still - dt * 2.0).max(0.0) };
        if self.still > STILL.1 {
            self.asleep = true;
            self.v = [Vec3::ZERO; BALLS];
        }
    }

    /// One step, which ends this long before the end of the frame.
    fn step(&mut self, h: f32, ends: f32, place: &impl Place, blocks: &[Block], tie: Option<Tie>, gravity: f32) {
        (self.held, self.kicked) = (self.held + h, self.kicked + h);
        self.beat += h;
        let pull = Vec3::NEG_Y * gravity + tie.map_or(Vec3::ZERO, |t| self.pulled(t, blocks, gravity));
        self.v.iter_mut().for_each(|v| *v = (*v + pull * h).clamp_length_max(FASTEST));
        if self.flails > 0.0 {
            self.flail(h);
        }
        let (was, came) = (self.p, self.v);
        for (p, v) in self.p.iter_mut().zip(self.v) {
            *p += v * h;
        }
        // Only what is near enough to matter.
        let mut near = [(Block::default(), Placed { at: Vec2::ZERO, sin: 0.0, cos: 1.0 }, Placed { at: Vec2::ZERO, sin: 0.0, cos: 1.0 }); 4];
        let mut count = 0;
        let hips = was[HIP];
        for b in blocks.iter().filter(|b| self.out_of != Some(b.vehicle)) {
            let (from, to) = (b.before(ends + h), b.before(ends));
            let q = from.to(hips);
            if count < near.len() && q.x.abs() < b.half.x + 2.2 && q.z.abs() < b.half.y + 2.2 && q.y < b.top + 2.2 {
                near[count] = (*b, from, to);
                count += 1;
            }
        }
        let near = &near[..count];
        let grounds: [(f32, Vec3); BALLS] = std::array::from_fn(|i| place.floor(self.p[i]));
        let mut metal: [Option<Touch>; BALLS] = [const { None }; BALLS];
        let mut stone: [Option<Vec3>; BALLS] = [None; BALLS];
        for _ in 0..ROUNDS {
            self.hold_together();
            for i in 0..BALLS {
                let radius = self.build.radius[i];
                if let Some(n) = place.walls(&mut self.p[i], radius) {
                    stone[i] = Some(n);
                }
                let (high, up) = grounds[i];
                let deep = high + radius - self.p[i].y;
                if deep > LEDGE + radius && was[i].y < high - LEDGE + radius {
                    // The face of a ledge, which it came at from below.
                    let n = flat(was[i] - self.p[i]);
                    (self.p[i].x, self.p[i].z) = (was[i].x, was[i].z);
                    stone[i] = Some(unit(n, Vec3::Z));
                } else if deep > 0.0 {
                    self.p[i] += up * deep * up.y;
                    stone[i] = Some(up);
                }
                // The last word, as nobody may end up in a truck.
                for (b, from, to) in near {
                    if let Some(n) = b.expel((from, to), was[i], &mut self.p[i], radius) {
                        metal[i] = Some(Touch { n, vel: b.speed_at(self.p[i]), of: METAL });
                    }
                }
            }
        }
        let mut touches = false;
        let mut worst: Option<(f32, usize)> = None;
        self.on_ground = false;
        for i in 0..BALLS {
            let mut v = (self.p[i] - was[i]) / h;
            let ground = stone[i].map(|n| Touch { n, vel: Vec3::ZERO, of: GROUND });
            self.on_ground |= ground.as_ref().is_some_and(|t| t.n.y > 0.5);
            for t in [ground.as_ref(), metal[i].as_ref()].into_iter().flatten() {
                touches = true;
                let coming = -(came[i] - t.vel).dot(t.n);
                let bounce = if coming > 1.0 { coming * t.of.0 } else { 0.0 };
                let rel = v - t.vel;
                let along = rel.dot(t.n);
                let across = rel - t.n * along;
                let grip = (t.of.1 * (coming.max(0.0) + bounce)).min(across.length());
                v = t.vel + t.n * along.max(bounce) + across - unit(across, Vec3::ZERO) * grip;
                self.hit = self.hit.max(coming * if i < ELBOW || i == HIP || i == HIP + 1 { 1.0 } else { 0.5 });
                if coming > 2.5 {
                    self.flails *= 0.5;
                }
            }
            if let Some(t) = &metal[i] {
                self.held = if t.n.y < 0.5 { 0.0 } else { self.held };
                let coming = -(came[i] - t.vel).dot(t.n);
                if t.n.y < 0.5 && worst.is_none_or(|w| coming > w.0) {
                    worst = Some((coming, i));
                }
            }
            self.v[i] = v.clamp_length_max(FASTEST);
        }
        self.aloft = if touches { 0.0 } else { self.aloft + h };
        // Whoever is hit hard hops up and aside instead of being pushed along by the bumper.
        if let Some((coming, i)) = worst.filter(|w| w.0 > 5.0 && self.kicked > 0.35)
            && let Some(t) = &metal[i]
        {
            self.kicked = 0.0;
            let along = Vec3::new(-t.n.z, 0.0, t.n.x);
            let from = near.iter().min_by(|a, b| a.0.at.distance(self.p[i].xz()).total_cmp(&b.0.at.distance(self.p[i].xz())));
            let side = from.map_or(1.0, |b| (self.p[i].xz() - b.0.at).dot(along.xz()).signum());
            let hop = Vec3::Y * (1.5 + 0.16 * coming).min(5.5) + along * side * (0.12 * coming).min(3.0);
            self.v.iter_mut().for_each(|v| *v += hop);
        }
        // On top of something, they slide off to the nearer side.
        for i in 0..BALLS {
            if let Some(t) = metal[i].as_ref().filter(|t| t.n.y > 0.5)
                && let Some((b, ..)) = near.iter().find(|n| n.0.has(self.p[i], self.build.radius[i] + 0.05))
            {
                let q = b.before(ends).to(self.p[i]);
                let off = b.before(ends).turned(Vec3::X * if q.x < 0.0 { -1.0 } else { 1.0 });
                self.v[i] += off * 7.0 * t.n.y * h;
            }
        }
        // The ground trips up whoever is still fast, so they roll on instead of sliding on their belly.
        let going = flat(self.velocity());
        if self.on_ground && going.length() > 3.0 {
            let over = Vec3::Y.cross(going).normalize();
            let middle = self.p.iter().sum::<Vec3>() / BALLS as f32;
            let turns = self.p.iter().zip(&self.v).map(|(p, v)| (p - middle).cross(*v - going).dot(over)).sum::<f32>()
                / self.p.iter().map(|p| (p - middle).reject_from_normalized(over).length_squared()).sum::<f32>().max(0.1);
            let more = (going.length() * 0.9 - turns).clamp(0.0, 60.0 * h);
            // Which costs speed, or they would roll on for a hundred meters.
            let slower = going.normalize() * ROLLS * h;
            for i in 0..BALLS {
                self.v[i] += over.cross(self.p[i] - middle) * more - slower;
            }
        }
        // Muscles and skin: limbs don't swing for ever.
        let stiff = 1.0 - (-h * if touches { 9.0 } else { 0.9 }).exp();
        for (a, b, _) in self.build.sticks {
            self.calm(a as usize, b as usize, stiff);
        }
        for side in 0..2 {
            self.calm(ELBOW + side, HAND + side, stiff);
            self.calm(KNEE + side, FOOT + side, stiff);
        }
        if self.on_ground {
            let slow = self.velocity().length();
            if slow < 1.5 {
                let keep = (-h * 6.0).exp();
                self.v.iter_mut().for_each(|v| *v *= keep);
            }
        }
    }

    /// Two that hang together go more alike.
    fn calm(&mut self, a: usize, b: usize, share: f32) {
        let (wa, wb) = (GIVES[a], GIVES[b]);
        let apart = (self.v[b] - self.v[a]) * share / (wa + wb);
        self.v[a] += apart * wa;
        self.v[b] -= apart * wb;
    }

    /// Towards where the rules have them. Behind a truck they wait until it has gone by, unless the rules have them over it.
    fn pulled(&self, tie: Tie, blocks: &[Block], gravity: f32) -> Vec3 {
        let hips = self.hips();
        let to = tie.at - hips;
        let (way, far) = (flat(to), flat(to).length() - SLACK);
        if far <= 0.0 {
            return Vec3::ZERO;
        }
        let behind = flat(tie.vel - self.velocity());
        let mut pull = (unit(way, Vec3::ZERO) * far * 30.0 + behind * 7.0 * far.min(1.0)).clamp_length_max(55.0);
        if self.held < 0.25 {
            pull *= 0.15;
        }
        if self.held < 0.25 && far > 0.6 && to.y > 1.0 {
            let top = blocks.iter().filter(|b| b.has(Vec3::new(hips.x, b.top, hips.z), 1.0)).fold(0.0, |m: f32, b| m.max(b.top));
            if hips.y < top + 0.4 && self.velocity().y < 7.0 {
                pull.y += gravity + 45.0;
            }
        }
        if self.aloft > 0.05 {
            // Nobody turns round in the air with nothing there, wherever the rules have stopped them.
            let going = flat(self.velocity());
            let ahead = unit(going, Vec3::ZERO);
            let along = pull.dot(ahead);
            pull += ahead * (along.max(-going.length() * STEERS.1) - along);
            pull = pull.clamp_length_max(STEERS.0);
        }
        pull
    }

    /// Rows with both arms and kicks, for as long as they are in the air.
    fn flail(&mut self, h: f32) {
        for side in 0..2 {
            let (sin, cos) = (self.beat * 14.0 + side as f32 * 1.9).sin_cos();
            let (up, _, front) = self.trunk();
            for (hand, from, much) in [(HAND + side, SHOULDER + side, 55.0), (FOOT + side, HIP + side, -40.0)] {
                let push = (up * sin + front * cos) * much * self.flails * h;
                self.v[hand] += push;
                self.v[from] -= push * GIVES[from] / GIVES[hand];
            }
        }
    }

    /// Up along the back, to the right, and out of the chest.
    fn trunk(&self) -> (Vec3, Vec3, Vec3) {
        let p = &self.p;
        let up = unit(p[SHOULDER] + p[SHOULDER + 1] - p[HIP] - p[HIP + 1], Vec3::Y);
        let right = unit((p[SHOULDER + 1] - p[SHOULDER]).reject_from_normalized(up), up.any_orthonormal_vector());
        (up, right, up.cross(right))
    }

    /// Pushes two balls apart or together until `by` is made up for.
    fn move_both(&mut self, a: usize, b: usize, by: Vec3) {
        let (wa, wb) = (GIVES[a], GIVES[b]);
        self.p[a] -= by * (wa / (wa + wb));
        self.p[b] += by * (wb / (wa + wb));
    }

    fn stick(&mut self, a: usize, b: usize, least: f32, most: f32) {
        let d = self.p[b] - self.p[a];
        let long = d.length();
        let want = long.clamp(least, most);
        if want != long {
            self.move_both(a, b, unit(d, Vec3::Y) * (want - long));
        }
    }

    /// Keeps a limb within an angle of where it can go.
    fn cone(&mut self, a: usize, b: usize, middle: Vec3, cos: f32) {
        let d = self.p[b] - self.p[a];
        let long = d.length().max(1e-4);
        let way = d / long;
        if way.dot(middle) < cos {
            let aside = unit(way.reject_from_normalized(middle), middle.any_orthonormal_vector());
            let to = (middle * cos + aside * (1.0 - cos * cos).sqrt()) * long;
            self.move_both(a, b, (to - d) * 0.6);
        }
    }

    fn hold_together(&mut self) {
        let f = self.build.frame;
        for i in 0..self.build.sticks.len() {
            let (a, b, long) = self.build.sticks[i];
            self.stick(a as usize, b as usize, long, long);
        }
        let (up, right, front) = self.trunk();
        // The waist gives a little, and the neck.
        let hips = unit((self.p[HIP + 1] - self.p[HIP]).reject_from_normalized(up), right);
        let (cos, sin) = (hips.dot(right), hips.cross(right).dot(up));
        let twist = sin.atan2(cos);
        let over = twist - twist.clamp(-0.6, 0.6);
        if over != 0.0 {
            for (joint, by) in [(SHOULDER, -over * 0.13), (HIP, over * 0.87)] {
                let turn = Quat::from_axis_angle(up, by);
                let middle = (self.p[joint] + self.p[joint + 1]) / 2.0;
                for i in [joint, joint + 1] {
                    self.p[i] = middle + turn * (self.p[i] - middle);
                }
            }
        }
        let neck = (self.p[SHOULDER] + self.p[SHOULDER + 1]) / 2.0;
        let (d, cos) = (self.p[HEAD] - neck, 0.74);
        let long = d.length().max(1e-4);
        if d.dot(up) < cos * long {
            let aside = unit(d.reject_from_normalized(up), front);
            let by = ((up * cos + aside * (1.0 - cos * cos).sqrt()) * long - d) * 0.6;
            self.lean_on(HEAD, &[SHOULDER, SHOULDER + 1], by);
        }
        for side in 0..2 {
            let out = right * if side == 0 { -1.0 } else { 1.0 };
            let (shoulder, elbow, hand) = (SHOULDER + side, ELBOW + side, HAND + side);
            let (hip, knee, foot) = (HIP + side, KNEE + side, FOOT + side);
            self.stick(elbow, hand, f.forearm, f.forearm);
            self.stick(knee, foot, f.shin, f.shin);
            let (arm, leg) = (f.arm + f.forearm, f.thigh + f.shin);
            self.stick(shoulder, hand, arm * 0.42, arm * 0.985);
            self.stick(hip, foot, leg * 0.42, leg * 0.985);
            self.cone(shoulder, elbow, unit(out * 0.8 + front * 0.6, out), -0.2);
            self.cone(hip, knee, unit(-up * 0.72 + front * 0.66 + out * 0.2, front), 0.3);
            // Knees bend backwards and elbows forwards, and neither to the side.
            self.hinge((shoulder, elbow, hand), -up, front, 0.02, 0.85);
            self.hinge((hip, knee, foot), -up, -front, 0.03, 0.3);
            for i in [elbow, hand, knee, foot] {
                self.off_trunk(i);
            }
        }
        self.stick(KNEE, KNEE + 1, 2.0 * f.leg_radius, f32::MAX);
        self.stick(FOOT, FOOT + 1, 2.0 * ANKLE, f32::MAX);
    }

    /// `rest` is where the upper half hangs, and `bends` where the lower one goes from there. That turns
    /// along with the upper half.
    fn hinge(&mut self, (a, b, c): (usize, usize, usize), rest: Vec3, bends: Vec3, least: f32, aside: f32) {
        let way = unit(self.p[b] - self.p[a], rest);
        let turn = if way.dot(rest) > -0.98 { Quat::from_rotation_arc(rest, way) } else { return };
        let (bends, d) = (turn * bends, self.p[c] - self.p[b]);
        let (into, long) = (d.dot(bends), d.length());
        if into < least * long {
            self.move_both(b, c, bends * (least * long - into) * 0.6);
        }
        let across = way.cross(bends);
        let off = d.dot(across);
        let over = off - off.clamp(-aside * long, aside * long);
        if over != 0.0 {
            self.move_both(b, c, -across * over * 0.6);
        }
    }

    /// Arms and legs lie on the belly and not in it.
    fn off_trunk(&mut self, i: usize) {
        let (low, high) = (self.hips(), (self.p[SHOULDER] + self.p[SHOULDER + 1]) / 2.0);
        let line = high - low;
        let t = ((self.p[i] - low).dot(line) / line.length_squared().max(1e-4)).clamp(0.0, 1.0);
        let d = self.p[i] - low - line * t;
        let room = self.build.frame.waist.1.lerp(self.build.frame.chest.1, t) + self.build.radius[i];
        // Next to where it hangs there is nothing to be kept out of.
        let long = d.length();
        if long < room && (0.12..0.9).contains(&t) {
            let by = unit(d, Vec3::Y) * (room - long) * 0.5;
            self.lean_on(i, &[SHOULDER, SHOULDER + 1, HIP, HIP + 1], by);
        }
    }

    /// Pushes a ball off some others. All in all they stay where they are, or they would get along by themselves.
    fn lean_on(&mut self, i: usize, others: &[usize], by: Vec3) {
        let (mine, theirs) = (1.0 / GIVES[i], others.iter().map(|&j| 1.0 / GIVES[j]).sum::<f32>());
        self.p[i] += by * theirs / (mine + theirs);
        others.iter().for_each(|&j| self.p[j] -= by * mine / (mine + theirs));
    }

    /// As it is drawn: the pose, and the transform from their feet to the road, whose `x` and `z` begin
    /// where those of the doll do.
    pub fn pose(&self) -> (Pose, Transform) {
        use Joint::*;
        // What is left of the time, or they would be a little behind the truck that they lie on.
        let p: [Vec3; BALLS] = std::array::from_fn(|i| self.p[i] + self.v[i] * self.left);
        let f = &self.build.frame;
        let (up, right, front) = self.trunk();
        let basis = |right: Vec3, up: Vec3| Quat::from_mat3(&Mat3::from_cols(right, up, right.cross(up)));
        let torso = basis(right, up);
        let legs = unit((p[HIP] - p[KNEE]).normalize_or_zero() + (p[HIP + 1] - p[KNEE + 1]).normalize_or_zero(), up);
        let across = unit(p[HIP + 1] - p[HIP], right);
        let bent = unit((up * 0.75 + legs * 0.25).reject_from_normalized(across), up);
        let hips = basis(across, bent);
        let mut pose = Pose { joints: [Quat::IDENTITY; JOINTS], hips: Vec3::ZERO, sink: 0.0 };
        pose.turn(Torso, hips.inverse() * torso);
        let middle = (p[HIP] + p[HIP + 1]) / 2.0;
        let skull = unit(p[HEAD] - (middle + up * f.torso), up);
        let head = basis(unit(right.reject_from_normalized(skull), right), skull);
        pose.turn(Head, torso.inverse() * head);
        let mut limb = |(a, b, c): (usize, usize, usize), (upper, lower, end): (Joint, Joint, Joint), on: Quat, bends: f32, droop: f32| {
            let (first, second) = (p[b] - p[a], p[c] - p[b]);
            let way = unit(first, -up);
            // What the inside of the elbow or the kneecap looks at. Hardly bent limbs don't say.
            let turned = if way.dot(-up) > -0.98 { Quat::from_rotation_arc(-up, way) * front } else { front };
            let looks = second.reject_from_normalized(way) / second.length().max(1e-4) * bends;
            let looks = looks + turned * (0.35 - looks.length()).max(0.0);
            let above = hang(way, looks);
            let below = hang(unit(second, way), looks);
            pose.turn(upper, on.inverse() * above).turn(lower, above.inverse() * below).turn(end, Quat::from_rotation_x(droop));
        };
        limb((SHOULDER, ELBOW, HAND), (ArmL, ForearmL, HandL), torso, 1.0, 0.25);
        limb((SHOULDER + 1, ELBOW + 1, HAND + 1), (ArmR, ForearmR, HandR), torso, 1.0, 0.25);
        limb((HIP, KNEE, FOOT), (ThighL, ShinL, FootL), hips, -1.0, -0.45);
        limb((HIP + 1, KNEE + 1, FOOT + 1), (ThighR, ShinR, FootR), hips, -1.0, -0.45);
        // The rig turns the hips where they are, so all that is left is where that is.
        pose.turn(Hips, hips);
        let stand = Vec3::Y * (f.thigh + f.shin + ANKLE);
        (pose, Transform::from_translation(middle - stand))
    }
}

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}
